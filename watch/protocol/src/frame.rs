use crate::{MAX_LEN, PLAIN_MAX};

/// A few bytes kept without allocation.
#[derive(Clone, Copy, Debug)]
pub struct Bytes<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

/// What travels over the radio, ready for `Api::send`.
pub type Frame = Bytes<MAX_LEN>;
/// An encoded [`Message`](crate::Message), before encryption.
pub type Plain = Bytes<PLAIN_MAX>;

impl<const N: usize> Bytes<N> {
    pub(crate) fn new() -> Self {
        Bytes { bytes: [0; N], len: 0 }
    }

    // Callers stay within N by construction: see the assertions in lib.rs and message.rs.
    pub(crate) fn push(&mut self, data: &[u8]) {
        self.bytes[self.len..self.len + data.len()].copy_from_slice(data);
        self.len += data.len();
    }

    pub(crate) fn as_mut_bytes(&mut self) -> &mut [u8] {
        &mut self.bytes[..self.len]
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}
