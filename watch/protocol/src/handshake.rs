//! Opens a session: HELLO from the watch, WELCOME from the phone. Both prove they know the pairing key.
//!
//! The watch has no source of randomness, so the two sides contribute different things. The phone sends 16 random
//! bytes, which make the session keys new. The watch sends a number it never sends twice, which lets it tell the answer
//! to this HELLO from a recording of an older one.

use crate::{Channel, Frame, HELLO, MAGIC, PairingKey, TAG_LEN, VERSION, WELCOME};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

/// Random bytes in a WELCOME.
pub const NONCE_LEN: usize = 16;
const HELLO_LEN: usize = 12 + TAG_LEN;
const WELCOME_LEN: usize = 4 + NONCE_LEN + TAG_LEN;

/// Identifies a HELLO, and must never repeat for a pairing key. `epoch` is stored on the watch and raised at every
/// start, before the first HELLO; `number` counts the HELLOs since then, so that storage is written once per start.
///
/// The order is the order in time: the phone refuses a HELLO that is not newer than the last one it accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HelloId {
    pub epoch: u32,
    pub number: u32,
}

/// A HELLO waiting for its WELCOME. Drop it once it gave a channel: a second channel from the same WELCOME would start
/// counting from zero again with the same keys.
pub struct Greeting {
    hello: Frame,
}

impl Greeting {
    pub fn new(key: &PairingKey, id: HelloId) -> Self {
        let mut hello = header(HELLO);
        hello.push(&id.epoch.to_le_bytes());
        hello.push(&id.number.to_le_bytes());
        let tag = authenticator(key, &[hello.as_bytes()]).finalize().into_bytes();
        hello.push(&tag[..TAG_LEN]);
        Greeting { hello }
    }

    pub fn frame(&self) -> &Frame {
        &self.hello
    }

    /// The watch's side of the session, if these bytes are the phone's answer to this very HELLO.
    pub fn finish(&self, key: &PairingKey, bytes: &[u8]) -> Option<Channel> {
        let (body, tag) = checked(bytes, WELCOME, WELCOME_LEN)?;
        authenticator(key, &[self.hello.as_bytes(), body]).verify_truncated_left(tag).ok()?;
        let (to_phone, to_watch) = session_keys(key, self.hello.as_bytes(), body);
        Some(Channel::new(&to_phone, &to_watch))
    }
}

/// The phone's first look at a HELLO: who sent it knows the key. The caller must still check that the id is newer than
/// the last one it accepted.
pub fn read_hello(key: &PairingKey, bytes: &[u8]) -> Option<HelloId> {
    let (body, tag) = checked(bytes, HELLO, HELLO_LEN)?;
    authenticator(key, &[body]).verify_truncated_left(tag).ok()?;
    let number = |at: usize| u32::from_le_bytes([body[at], body[at + 1], body[at + 2], body[at + 3]]);
    Some(HelloId { epoch: number(4), number: number(8) })
}

/// The WELCOME for a HELLO that [`read_hello`] accepted, and the phone's side of the session. `nonce` comes from a
/// cryptographic random generator.
///
/// The Android companion has its own implementation. This one serves the tests.
pub fn answer(key: &PairingKey, hello: &[u8], nonce: &[u8; NONCE_LEN]) -> (Frame, Channel) {
    let mut welcome = header(WELCOME);
    welcome.push(nonce);
    let (to_phone, to_watch) = session_keys(key, hello, welcome.as_bytes());
    let tag = authenticator(key, &[hello, welcome.as_bytes()]).finalize().into_bytes();
    welcome.push(&tag[..TAG_LEN]);
    (welcome, Channel::new(&to_watch, &to_phone))
}

fn header(kind: u8) -> Frame {
    let mut frame = Frame::new();
    frame.push(&MAGIC);
    frame.push(&[VERSION, kind]);
    frame
}

/// Splits off the tag of a frame with the expected kind and length.
fn checked(bytes: &[u8], kind: u8, len: usize) -> Option<(&[u8], &[u8])> {
    let expected = bytes.len() == len && bytes[..2] == MAGIC && bytes[2..4] == [VERSION, kind];
    expected.then(|| bytes.split_at(len - TAG_LEN))
}

/// HMAC-SHA256 over the parts, with a key that is used for nothing else.
fn authenticator(key: &PairingKey, parts: &[&[u8]]) -> Hmac<Sha256> {
    hmac(&expand(&key.to_bytes(), b"cmflab v2 handshake"), parts)
}

/// For keys of at most 64 bytes, the block of SHA-256; all of ours are shorter.
fn hmac(key: &[u8], parts: &[&[u8]]) -> Hmac<Sha256> {
    // HMAC fills a shorter key with zeros; doing it here leaves no length to go wrong
    let mut block = [0; 64];
    block[..key.len()].copy_from_slice(key);
    let mut mac = <Hmac<Sha256> as KeyInit>::new(&block.into());
    parts.iter().for_each(|part| mac.update(part));
    mac
}

/// HKDF-Extract (RFC 5869).
pub(crate) fn extract(salt: &[u8], secret: &[u8]) -> [u8; 32] {
    hmac(salt, &[secret]).finalize().into_bytes().into()
}

/// The keys (watch to phone, phone to watch), from the pairing key and what both sides contributed.
fn session_keys(key: &PairingKey, hello: &[u8], welcome: &[u8]) -> ([u8; 32], [u8; 32]) {
    let mut salt = [0; 8 + NONCE_LEN];
    salt[..8].copy_from_slice(&hello[4..12]);
    salt[8..].copy_from_slice(&welcome[4..4 + NONCE_LEN]);
    let session = extract(&salt, &key.to_bytes());
    (expand(&session, b"cmflab v2 watch to phone"), expand(&session, b"cmflab v2 phone to watch"))
}

/// HKDF-Expand (RFC 5869) for 32 bytes, which are its first block. The `hkdf` crate does the same for any length, and
/// takes 1 KB more on the watch.
fn expand(key: &[u8; 32], purpose: &[u8]) -> [u8; 32] {
    hmac(key, &[purpose, &[1]]).finalize().into_bytes().into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Message;

    const ID: HelloId = HelloId { epoch: 3, number: 1 };
    const NONCE: [u8; NONCE_LEN] = [9; NONCE_LEN];

    fn key(byte: u8) -> PairingKey {
        PairingKey::from_bytes([byte; 32])
    }

    #[test]
    fn a_handshake_gives_matching_channels() {
        let greeting = Greeting::new(&key(1), ID);
        let hello = greeting.frame().as_bytes();
        assert_eq!(read_hello(&key(1), hello), Some(ID));
        let (welcome, mut phone) = answer(&key(1), hello, &NONCE);
        let mut watch = greeting.finish(&key(1), welcome.as_bytes()).expect("refused");

        let frame = watch.seal(&Message::Ping.encode()).unwrap();
        assert!(phone.open(frame.as_bytes()).is_ok());
        let frame = phone.seal(&Message::Pong.encode()).unwrap();
        assert!(watch.open(frame.as_bytes()).is_ok());
    }

    #[test]
    fn another_key_is_refused_on_both_sides() {
        let greeting = Greeting::new(&key(1), ID);
        let hello = greeting.frame().as_bytes();
        assert_eq!(read_hello(&key(2), hello), None);
        assert!(greeting.finish(&key(1), answer(&key(2), hello, &NONCE).0.as_bytes()).is_none());
    }

    #[test]
    fn a_recorded_welcome_does_not_answer_a_new_hello() {
        let old = Greeting::new(&key(1), ID);
        let (recorded, _) = answer(&key(1), old.frame().as_bytes(), &NONCE);
        let new = Greeting::new(&key(1), HelloId { number: 2, ..ID });
        assert!(new.finish(&key(1), recorded.as_bytes()).is_none());
    }

    #[test]
    fn sessions_do_not_share_keys() {
        let greeting = Greeting::new(&key(1), ID);
        let hello = greeting.frame().as_bytes();
        let (first, _) = answer(&key(1), hello, &NONCE);
        let (_, mut second) = answer(&key(1), hello, &[8; NONCE_LEN]);
        let mut watch = greeting.finish(&key(1), first.as_bytes()).unwrap();
        assert!(second.open(watch.seal(&Message::Ping.encode()).unwrap().as_bytes()).is_err());
    }

    #[test]
    fn changing_any_bit_is_noticed() {
        let greeting = Greeting::new(&key(1), ID);
        let hello = greeting.frame().as_bytes();
        let (welcome, _) = answer(&key(1), hello, &NONCE);
        let flipped = |bytes: &[u8], bit: usize| {
            let mut bytes = bytes.to_vec();
            bytes[bit / 8] ^= 1 << (bit % 8);
            bytes
        };
        for bit in 0..HELLO_LEN * 8 {
            assert_eq!(read_hello(&key(1), &flipped(hello, bit)), None, "hello bit {bit}");
        }
        for bit in 0..WELCOME_LEN * 8 {
            assert!(greeting.finish(&key(1), &flipped(welcome.as_bytes(), bit)).is_none(), "welcome bit {bit}");
        }
    }

    #[test]
    fn hello_ids_are_ordered_in_time() {
        assert!(HelloId { epoch: 4, number: 0 } > HelloId { epoch: 3, number: 900 });
        assert!(HelloId { epoch: 3, number: 2 } > ID);
    }
}
