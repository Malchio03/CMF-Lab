//! Settings, and pairing or forgetting the phone.

use crate::store::Settings;
use crate::ui::{ACCENT, MUTED, Pill, WARNING, clear, line};
use cmf_wp2_ui::Surface;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Vibrate,
    StayOn,
    /// Pair, or forget the phone that is paired.
    Phone,
}

const ITEMS: [Item; 3] = [Item::Vibrate, Item::StayOn, Item::Phone];

/// What the user has to know about the phone here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phone {
    Unpaired,
    Paired,
    /// Forgetting was tapped once and has to be tapped again.
    Confirm,
}

fn pill(row: usize) -> Pill {
    Pill { y: 156 + 78 * row as i32, w: 360, h: 66 }
}

pub fn item_at(x: i32, y: i32) -> Option<Item> {
    (0..ITEMS.len()).find(|&row| pill(row).contains(x, y)).map(|row| ITEMS[row])
}

pub fn draw(s: &mut impl Surface, settings: Settings, phone: Phone, storage_failed: bool, pressed: Option<Item>) {
    clear(s);
    line(s, 72, "Settings", 240, ACCENT);
    let on_off = |on: bool| if on { "On" } else { "Off" };
    for (row, item) in ITEMS.into_iter().enumerate() {
        let (label, value) = match (item, phone) {
            (Item::Vibrate, _) => ("Vibrate on tap", on_off(settings.vibrate)),
            (Item::StayOn, _) => ("Keep screen on", on_off(settings.stay_on)),
            (Item::Phone, Phone::Unpaired) => ("Pair a phone", ""),
            (Item::Phone, Phone::Paired) => ("Forget the phone", ""),
            (Item::Phone, Phone::Confirm) => ("Tap again to forget", ""),
        };
        pill(row).draw(s, label, value, pressed == Some(item));
    }
    if storage_failed {
        line(s, 370, "The watch cannot save", 280, WARNING);
    } else {
        line(s, 370, concat!("Version ", env!("CARGO_PKG_VERSION")), 280, MUTED);
    }
}

#[cfg(test)]
pub(crate) fn centre_of(item: Item) -> (i32, i32) {
    (cmf_wp2_ui::C, pill(ITEMS.iter().position(|i| *i == item).unwrap()).y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::assert_on_the_panel;

    #[test]
    fn every_item_can_be_tapped() {
        for item in ITEMS {
            let (x, y) = centre_of(item);
            assert_eq!(item_at(x, y), Some(item));
        }
    }

    #[test]
    fn everything_stays_on_the_round_panel() {
        for phone in [Phone::Unpaired, Phone::Paired, Phone::Confirm] {
            assert_on_the_panel(|s| draw(s, Settings::default(), phone, true, None));
        }
    }
}
