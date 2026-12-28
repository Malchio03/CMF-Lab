//! What survives a restart: the pairing key, the epoch and the settings, in the SDK's one blob per app.

use cmflab_protocol::PairingKey;

pub const LEN: usize = 42;
const MAGIC: [u8; 4] = *b"CLS1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// A short tick when a tap is taken.
    pub vibrate: bool,
    /// Keep the screen on while the app is open. Costs battery.
    pub stay_on: bool,
}

/// The key, and how many times the app started with it: see `HelloId`.
#[derive(Clone)]
pub struct Pairing {
    pub key: PairingKey,
    pub epoch: u32,
}

#[derive(Clone)]
pub struct Store {
    pub pairing: Option<Pairing>,
    pub settings: Settings,
}

impl Store {
    /// Of a watch on which the app never ran.
    pub const fn new() -> Self {
        Store { pairing: None, settings: Settings { vibrate: true, stay_on: false } }
    }

    /// Anything that is not a whole, known blob counts as empty: the user pairs again.
    pub fn read(bytes: &[u8]) -> Self {
        let Ok(bytes) = <&[u8; LEN]>::try_from(bytes) else { return Self::new() };
        if bytes[..4] != MAGIC || bytes[4] > 1 || bytes[5] > 1 {
            return Self::new();
        }
        let epoch = u32::from_le_bytes([bytes[6], bytes[7], bytes[8], bytes[9]]);
        let mut key = [0; 32];
        key.copy_from_slice(&bytes[10..]);
        Store {
            // epoch 0 is never stored for a paired phone
            pairing: (epoch != 0).then(|| Pairing { key: PairingKey::from_bytes(key), epoch }),
            settings: Settings { vibrate: bytes[4] == 1, stay_on: bytes[5] == 1 },
        }
    }

    pub fn write(&self) -> [u8; LEN] {
        let mut out = [0; LEN];
        out[..4].copy_from_slice(&MAGIC);
        out[4] = self.settings.vibrate.into();
        out[5] = self.settings.stay_on.into();
        if let Some(pairing) = &self.pairing {
            out[6..10].copy_from_slice(&pairing.epoch.to_le_bytes());
            out[10..].copy_from_slice(&pairing.key.to_bytes());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_comes_back() {
        let settings = Settings { vibrate: false, stay_on: true };
        let pairing = Some(Pairing { key: PairingKey::from_bytes([7; 32]), epoch: 0x01020304 });
        let read = Store::read(&Store { pairing, settings }.write());
        assert_eq!(read.settings, settings);
        let pairing = read.pairing.unwrap();
        assert_eq!((pairing.epoch, pairing.key.to_bytes()), (0x01020304, [7; 32]));
        assert!(Store::read(&Store { pairing: None, settings }.write()).pairing.is_none());
    }

    #[test]
    fn garbage_is_an_empty_store() {
        for bytes in [&[][..], &[0xFF; LEN], &[0; LEN - 1], b"CLS1"] {
            let store = Store::read(bytes);
            assert!(store.pairing.is_none());
            assert_eq!(store.settings, Store::new().settings);
        }
    }
}
