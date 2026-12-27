/// A short text kept without allocation.
#[derive(Clone, Copy)]
pub struct Text<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> Text<N> {
    pub const fn new() -> Self {
        Text { bytes: [0; N], len: 0 }
    }

    /// Keeps at most `N` bytes, cut at a character boundary.
    pub fn set(&mut self, text: &str) {
        let text = &text[..text.floor_char_boundary(N)];
        self.bytes[..text.len()].copy_from_slice(text.as_bytes());
        self.len = text.len();
    }

    pub fn as_str(&self) -> &str {
        // `set` only stores whole characters, so this cannot fail.
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or_default()
    }
}
