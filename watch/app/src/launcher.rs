//! The first screen: the time, the four functions, and what opens the marked one.

use crate::app::{Clock, Screen};
use crate::glyphs::{BLUETOOTH, BODY, GEAR, MAPS, METROLIST, SPOTIFY, WHATSAPP};
use crate::link::Status;
use crate::paint::{Ink, Symbol};
use crate::ui::{ACCENT, Area, BACKGROUND, Look, MUTED, TEXT, clear, line, trouble};
use crate::words;
use cmf_wp2_ui::{C, ONE, Surface, draw as shape};
use cmflab_protocol::{PlayerId, Text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    Icon(Screen),
    /// The button at the bottom.
    Open,
    Settings,
}

struct Entry {
    screen: Screen,
    label: &'static str,
    symbol: &'static Symbol,
}

/// In the order in which the crown goes through them.
const ENTRIES: [Entry; 4] = [
    Entry { screen: Screen::Messages, label: words::WHATSAPP, symbol: &WHATSAPP },
    Entry { screen: Screen::Music(PlayerId::Spotify), label: words::SPOTIFY, symbol: &SPOTIFY },
    Entry { screen: Screen::Music(PlayerId::Metrolist), label: words::METROLIST, symbol: &METROLIST },
    Entry { screen: Screen::Map, label: words::MAPS, symbol: &MAPS },
];

/// Centre of an icon, and how far below it the label is.
const fn place(index: usize) -> (i32, i32) {
    (C + if index.is_multiple_of(2) { -84 } else { 84 }, if index < 2 { 134 } else { 270 })
}
const LABEL: i32 = 62;
const RING: i32 = 47;

const OPEN: Area = Area { x: C, y: 392, w: 146, h: 46 };
const GEAR_Y: i32 = 440;

pub fn touch_at(x: i32, y: i32) -> Option<Touch> {
    if OPEN.contains(x, y) {
        return Some(Touch::Open);
    }
    if y > OPEN.y + OPEN.h / 2 {
        return Some(Touch::Settings);
    }
    let cell = |&index: &usize| {
        let (icon_x, icon_y) = place(index);
        (x - icon_x).abs() < 80 && (icon_y - 58..icon_y + 76).contains(&y)
    };
    (0..ENTRIES.len()).find(cell).map(|index| Touch::Icon(ENTRIES[index].screen))
}

/// The entry that many turns of the crown away.
pub fn turned(from: Screen, turns: i32) -> Screen {
    let last = ENTRIES.len() as i32 - 1;
    let index = ENTRIES.iter().position(|entry| entry.screen == from).unwrap_or(0) as i32;
    ENTRIES[(index + turns).clamp(0, last) as usize].screen
}

pub fn draw(s: &mut impl Surface, clock: Option<Clock>, status: Status, marked: Screen, pressed: Option<Touch>) {
    clear(s);
    if let Some(clock) = clock {
        let mut text = Text::new();
        clock.write(&mut text);
        line(s, 36, text.as_str(), 100, TEXT);
    }
    if let Some((text, colour)) = trouble(status) {
        // without this symbol the user would not know what is missing
        let x = C - (BODY.width(text) + 24) / 2;
        BLUETOOTH.centred(s, x + 6, 66, Ink(colour, BACKGROUND));
        BODY.draw(s, x + 24, 66, text, Ink(colour, BACKGROUND));
    }
    for (index, entry) in ENTRIES.iter().enumerate() {
        let (x, y) = place(index);
        let colour = if entry.screen == marked { ACCENT } else { TEXT };
        let under = if pressed == Some(Touch::Icon(entry.screen)) { BACKGROUND.mix(TEXT, ONE / 5) } else { BACKGROUND };
        if under != BACKGROUND {
            shape::disc(s, x, y, RING, under, BACKGROUND);
        }
        if entry.screen == marked {
            shape::ring(s, x, y, RING - 3, RING, ACCENT, under);
        }
        entry.symbol.centred(s, x, y, Ink(colour, under));
        BODY.centred(s, x, y + LABEL, entry.label, Ink(TEXT, BACKGROUND));
    }
    let label = if status == Status::Off { words::PAIR } else { words::OPEN };
    OPEN.pill(s, label, Look::Main, pressed == Some(Touch::Open));
    let gear = if pressed == Some(Touch::Settings) { TEXT } else { MUTED };
    GEAR.centred(s, C, GEAR_Y, Ink(gear, BACKGROUND));
}

#[cfg(test)]
pub(crate) fn centre_of(screen: Screen) -> (i32, i32) {
    match ENTRIES.iter().position(|e| e.screen == screen) {
        Some(index) => place(index),
        None => (C, GEAR_Y),
    }
}

#[cfg(test)]
pub(crate) const OPEN_CENTRE: (i32, i32) = (OPEN.x, OPEN.y);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::assert_on_the_panel;

    #[test]
    fn every_icon_and_its_label_can_be_tapped() {
        for entry in ENTRIES {
            let (x, y) = centre_of(entry.screen);
            assert_eq!(touch_at(x, y), Some(Touch::Icon(entry.screen)));
            assert_eq!(touch_at(x, y + LABEL), Some(Touch::Icon(entry.screen)));
        }
        assert_eq!(touch_at(OPEN.x, OPEN.y), Some(Touch::Open));
        assert_eq!(touch_at(C, GEAR_Y), Some(Touch::Settings));
        assert_eq!(touch_at(C, 30), None);
    }

    #[test]
    fn the_crown_stops_at_both_ends() {
        let (first, last) = (Screen::Messages, Screen::Map);
        assert_eq!(turned(first, -1), first);
        assert_eq!(turned(first, 1), Screen::Music(PlayerId::Spotify));
        assert_eq!(turned(first, 9), last);
        assert_eq!(turned(last, 1), last);
    }

    #[test]
    fn everything_stays_on_the_round_panel() {
        let clock = Some(Clock { hour: 20, minute: 58, second: 0 });
        for entry in ENTRIES {
            assert_on_the_panel(|s| draw(s, clock, Status::NoPhone, entry.screen, Some(Touch::Icon(entry.screen))));
        }
        assert_on_the_panel(|s| draw(s, None, Status::Off, Screen::Map, None));
    }
}
