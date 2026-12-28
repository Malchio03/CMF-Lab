//! Settings, and pairing or forgetting the phone.

use crate::glyphs::BODY;
use crate::paint::Ink;
use crate::store::Settings;
use crate::ui::{ACCENT, Area, Look, MUTED, TEXT, WARNING, clear, heading, line};
use crate::words;
use cmf_wp2_ui::{C, Surface};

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

fn area(row: usize) -> Area {
    Area { x: C, y: 134 + 80 * row as i32, w: 360, h: 66 }
}

pub fn item_at(x: i32, y: i32) -> Option<Item> {
    (0..ITEMS.len()).find(|&row| area(row).contains(x, y)).map(|row| ITEMS[row])
}

pub fn draw(s: &mut impl Surface, settings: Settings, phone: Phone, storage_failed: bool, pressed: Option<Item>) {
    clear(s);
    heading(s, words::SETTINGS, TEXT);
    for (row, item) in ITEMS.into_iter().enumerate() {
        let (label, on) = match (item, phone) {
            (Item::Vibrate, _) => (words::VIBRATE, Some(settings.vibrate)),
            (Item::StayOn, _) => (words::STAY_ON, Some(settings.stay_on)),
            (Item::Phone, Phone::Unpaired) => (words::PAIR_PHONE, None),
            (Item::Phone, Phone::Paired) => (words::FORGET_PHONE, None),
            (Item::Phone, Phone::Confirm) => (words::FORGET_SURE, None),
        };
        let (area, is_pressed) = (area(row), pressed == Some(item));
        let Some(on) = on else {
            let look = if phone == Phone::Confirm { Look::Final } else { Look::Plain };
            area.pill(s, label, look, is_pressed);
            continue;
        };
        let Ink(text, fill) = area.fill(s, Look::Plain, area.h / 2, is_pressed);
        BODY.draw(s, C - area.w / 2 + 32, area.y, label, Ink(text, fill));
        let (value, colour) = if on { (words::ON, ACCENT) } else { (words::OFF, MUTED) };
        BODY.draw(s, C + area.w / 2 - 32 - BODY.width(value), area.y, value, Ink(colour, fill));
    }
    let (text, colour) = if storage_failed { (words::NO_STORAGE, WARNING) } else { (words::VERSION, MUTED) };
    line(s, 372, text, 280, colour);
}

#[cfg(test)]
pub(crate) fn centre_of(item: Item) -> (i32, i32) {
    (C, area(ITEMS.iter().position(|i| *i == item).unwrap()).y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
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
            assert_on_the_panel(|s| draw(s, Store::new().settings, phone, true, None));
        }
    }
}
