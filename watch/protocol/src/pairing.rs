//! The code the phone shows and the user types on the watch, and the key made from it.

use hkdf::Hkdf;
use sha2::Sha256;

/// Digits in a pairing code: 22 random ones and 2 check digits.
pub const CODE_LEN: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeError {
    /// Not 24 digits.
    Format,
    /// The check digits do not match: something was typed wrong.
    Checksum,
}

/// 24 digits whose check digits are right (ISO 7064, MOD 97-10, as in an IBAN: the whole number leaves 1 when divided
/// by 97). That catches every wrong digit and every swap of two neighbours on the watch itself. Without it, a typing
/// mistake would look exactly like a phone out of range.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PairingCode([u8; CODE_LEN]);

impl PairingCode {
    /// From ASCII digits, without separators.
    pub fn parse(digits: &[u8]) -> Result<Self, CodeError> {
        let digits: [u8; CODE_LEN] = digits.try_into().map_err(|_| CodeError::Format)?;
        if !digits.iter().all(u8::is_ascii_digit) {
            return Err(CodeError::Format);
        }
        let remainder = digits.iter().fold(0, |r, d| (r * 10 + u32::from(d - b'0')) % 97);
        if remainder == 1 { Ok(PairingCode(digits)) } else { Err(CodeError::Checksum) }
    }
}

/// The long-term secret, 32 bytes derived from the code. Both sides store it and forget the code.
///
/// It has no `Debug`, so that it cannot end up in a log by accident.
#[derive(Clone, PartialEq, Eq)]
pub struct PairingKey([u8; 32]);

impl PairingKey {
    pub fn from_code(code: &PairingCode) -> Self {
        let (key, _) = Hkdf::<Sha256>::extract(Some(b"cmflab v2 pairing"), &code.0);
        PairingKey(key.into())
    }

    /// From storage.
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        PairingKey(bytes)
    }

    /// For storage only.
    pub fn to_bytes(&self) -> [u8; 32] {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &[u8; CODE_LEN] = b"123456789012345678901235";

    #[test]
    fn a_right_code_is_accepted() {
        assert!(PairingCode::parse(CODE).is_ok());
    }

    #[test]
    fn every_wrong_digit_is_caught() {
        for at in 0..CODE_LEN {
            for digit in b'0'..=b'9' {
                let mut code = *CODE;
                code[at] = digit;
                assert_eq!(PairingCode::parse(&code).is_ok(), digit == CODE[at], "digit {at} = {digit}");
            }
        }
    }

    #[test]
    fn every_swap_of_neighbours_is_caught() {
        for at in 0..CODE_LEN - 1 {
            let mut code = *CODE;
            code.swap(at, at + 1);
            assert_eq!(PairingCode::parse(&code).is_ok(), code == *CODE, "swap at {at}");
        }
    }

    #[test]
    fn other_lengths_and_characters_are_refused() {
        assert!(PairingCode::parse(b"") == Err(CodeError::Format));
        assert!(PairingCode::parse(&CODE[..23]) == Err(CodeError::Format));
        assert!(PairingCode::parse(b"12345678901234567890120x") == Err(CodeError::Format));
    }
}
