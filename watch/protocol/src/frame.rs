use crate::MAX_LEN;

/// One encoded message, ready for `Api::send`.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    bytes: [u8; MAX_LEN],
    len: usize,
}

impl Frame {
    pub(crate) fn new() -> Self {
        Frame { bytes: [0; MAX_LEN], len: 0 }
    }

    // Callers stay within MAX_LEN by construction: see the assertion in lib.rs.
    pub(crate) fn push(&mut self, data: &[u8]) {
        self.bytes[self.len..self.len + data.len()].copy_from_slice(data);
        self.len += data.len();
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}
