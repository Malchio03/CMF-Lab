use core::fmt;

/// A short text kept without allocation.
#[derive(Clone, Copy, Eq)]
pub struct Text<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> Default for Text<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> PartialEq for Text<N> {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str() // what an earlier, longer text left behind does not count
    }
}

impl<const N: usize> fmt::Debug for Text<N> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.as_str().fmt(f)
    }
}

impl<const N: usize> Text<N> {
    /// Keeps at most `N` bytes of `text`.
    pub fn of(text: &str) -> Self {
        let mut new = Self::new();
        new.set(text);
        new
    }

    pub const fn new() -> Self {
        Text { bytes: [0; N], len: 0 }
    }

    /// Keeps at most `N` bytes, cut at a character boundary.
    pub fn set(&mut self, text: &str) {
        self.len = 0;
        self.push(text);
    }

    /// Adds what still fits, cut at a character boundary.
    pub fn push(&mut self, text: &str) {
        let text = &text[..text.floor_char_boundary(N - self.len)];
        self.bytes[self.len..self.len + text.len()].copy_from_slice(text.as_bytes());
        self.len += text.len();
    }

    /// Takes the last character away.
    pub fn pop(&mut self) {
        self.len = self.as_str().char_indices().next_back().map_or(0, |(at, _)| at);
    }

    pub fn as_str(&self) -> &str {
        text(&self.bytes, self.len)
    }
}

/// One function for all lengths of [`Text`].
#[inline(never)]
fn text(bytes: &[u8], len: usize) -> &str {
    // `push` only stores whole characters, so this cannot fail.
    core::str::from_utf8(&bytes[..len]).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pop_takes_a_whole_character() {
        let mut text = Text::<8>::of("sìx");
        for left in ["sì", "s", "", ""] {
            text.pop();
            assert_eq!(text.as_str(), left);
        }
    }
}
