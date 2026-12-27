//! One encrypted session: ChaCha20-Poly1305 with a key per direction and a counter that only grows.

use crate::{Frame, HEADER_LEN, MAGIC, Plain, SEALED, TAG_LEN, VERSION};
use chacha20poly1305::{AeadInOut, ChaCha20Poly1305, KeyInit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// Not an encrypted frame of this version.
    NotSealed,
    /// The counter is not higher than the last accepted one.
    Replayed,
    /// Another key, or the bytes were changed.
    Forged,
}

/// A session, seen from one side. It is made by the handshake and dropped when the link is lost: there is no way to
/// reset its counters, because using a counter twice with the same key would reveal both messages.
pub struct Channel {
    seal: ChaCha20Poly1305,
    open: ChaCha20Poly1305,
    /// Counter of the next frame; `None` once all are used.
    next: Option<u32>,
    /// Lowest counter still acceptable from the other side; `None` once the highest was used.
    expected: Option<u32>,
}

impl Channel {
    pub(crate) fn new(seal_key: &[u8; 32], open_key: &[u8; 32]) -> Self {
        Channel {
            seal: ChaCha20Poly1305::new(seal_key.into()),
            open: ChaCha20Poly1305::new(open_key.into()),
            next: Some(0),
            expected: Some(0),
        }
    }

    /// Encrypts one message. The counter is used up even if the frame is then not sent. `None` after 2^32 messages:
    /// the session is over.
    pub fn seal(&mut self, plain: &Plain) -> Option<Frame> {
        let counter = self.next?;
        self.next = counter.checked_add(1);

        let mut frame = Frame::new();
        frame.push(&MAGIC);
        frame.push(&[VERSION, SEALED]);
        frame.push(&counter.to_le_bytes());
        frame.push(plain.as_bytes());
        let (header, body) = frame.as_mut_bytes().split_at_mut(HEADER_LEN);
        let tag = self.seal.encrypt_inout_detached(&nonce(counter).into(), header, body.into()).ok()?;
        frame.push(&tag);
        Some(frame)
    }

    /// Decrypts one frame. Counters may skip, because messages get lost, but never go back. A frame that is refused
    /// changes nothing.
    pub fn open(&mut self, bytes: &[u8]) -> Result<Plain, OpenError> {
        let (header, body) = bytes.split_at_checked(HEADER_LEN).ok_or(OpenError::NotSealed)?;
        let (body, tag) = body.split_last_chunk::<TAG_LEN>().ok_or(OpenError::NotSealed)?;
        if header[..2] != MAGIC || header[2..4] != [VERSION, SEALED] || body.len() > crate::PLAIN_MAX {
            return Err(OpenError::NotSealed);
        }
        let counter = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
        if self.expected.is_none_or(|expected| counter < expected) {
            return Err(OpenError::Replayed);
        }

        let mut plain = Plain::new();
        plain.push(body);
        self.open
            .decrypt_inout_detached(&nonce(counter).into(), header, plain.as_mut_bytes().into(), tag.into())
            .map_err(|_| OpenError::Forged)?;
        // only now: a forged frame with a high counter must not lock the real ones out
        self.expected = counter.checked_add(1);
        Ok(plain)
    }
}

fn nonce(counter: u32) -> [u8; 12] {
    let mut nonce = [0; 12];
    nonce[4..8].copy_from_slice(&counter.to_le_bytes());
    nonce
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MAX_LEN, Message, PLAIN_MAX};

    fn pair() -> (Channel, Channel) {
        let (a, b) = ([1; 32], [2; 32]);
        (Channel::new(&a, &b), Channel::new(&b, &a))
    }

    fn ping() -> Plain {
        Message::Ping.encode()
    }

    #[test]
    fn both_directions_work() {
        let (mut watch, mut phone) = pair();
        for _ in 0..3 {
            let frame = watch.seal(&ping()).unwrap();
            assert_eq!(phone.open(frame.as_bytes()).unwrap().as_bytes(), ping().as_bytes());
            let frame = phone.seal(&Message::Pong.encode()).unwrap();
            assert_eq!(Message::decode(watch.open(frame.as_bytes()).unwrap().as_bytes()), Ok(Message::Pong));
        }
    }

    #[test]
    fn a_repeated_or_late_frame_is_refused() {
        let (mut watch, mut phone) = pair();
        let first = watch.seal(&ping()).unwrap();
        let second = watch.seal(&ping()).unwrap();
        assert!(phone.open(second.as_bytes()).is_ok(), "a gap is not an error");
        assert_eq!(phone.open(second.as_bytes()).unwrap_err(), OpenError::Replayed);
        assert_eq!(phone.open(first.as_bytes()).unwrap_err(), OpenError::Replayed);
    }

    #[test]
    fn a_frame_sent_back_to_its_sender_is_refused() {
        let (mut watch, _) = pair();
        let frame = watch.seal(&ping()).unwrap();
        assert_eq!(watch.open(frame.as_bytes()).unwrap_err(), OpenError::Forged);
    }

    #[test]
    fn changing_any_bit_is_noticed_and_harmless() {
        let (mut watch, mut phone) = pair();
        let frame = watch.seal(&ping()).unwrap();
        for bit in 0..frame.as_bytes().len() * 8 {
            let mut bytes = frame.as_bytes().to_vec();
            bytes[bit / 8] ^= 1 << (bit % 8);
            assert!(phone.open(&bytes).is_err(), "bit {bit}");
        }
        assert!(phone.open(frame.as_bytes()).is_ok(), "the forgeries must not move the counter");
    }

    #[test]
    fn any_length_is_handled() {
        let (_, mut phone) = pair();
        let mut bytes = b"CL\x02\x02".to_vec();
        bytes.resize(300, 0);
        for len in 0..bytes.len() {
            assert!(phone.open(&bytes[..len]).is_err());
        }
    }

    #[test]
    fn the_longest_message_fills_a_frame() {
        let (mut watch, mut phone) = pair();
        let mut plain = Plain::new();
        plain.push(&[7; PLAIN_MAX]);
        let frame = watch.seal(&plain).unwrap();
        assert_eq!(frame.as_bytes().len(), MAX_LEN);
        assert_eq!(phone.open(frame.as_bytes()).unwrap().as_bytes(), [7; PLAIN_MAX]);
    }

    #[test]
    fn a_counter_is_never_used_twice() {
        let (mut watch, mut phone) = pair();
        watch.next = Some(u32::MAX);
        let last = watch.seal(&ping()).unwrap();
        assert!(watch.seal(&ping()).is_none());
        assert!(phone.open(last.as_bytes()).is_ok());
        assert_eq!(phone.open(last.as_bytes()).unwrap_err(), OpenError::Replayed);
    }
}
