//! The first screen: where to go, and whether the phone is there.

use crate::app::Screen;
use crate::link::Status;
use crate::ui::{ACCENT, MUTED, Pill, WARNING, clear, line};
use cmf_wp2_ui::Surface;

const ENTRIES: [(Screen, &str); 3] =
    [(Screen::Music, "Music"), (Screen::Messages, "Messages"), (Screen::Settings, "Settings")];

fn pill(row: usize) -> Pill {
    Pill { y: 176 + 74 * row as i32, w: 330, h: 64 }
}

pub fn entry_at(x: i32, y: i32) -> Option<Screen> {
    ENTRIES.iter().enumerate().find(|(row, _)| pill(*row).contains(x, y)).map(|(_, entry)| entry.0)
}

pub fn draw(s: &mut impl Surface, status: Status, pressed: Option<Screen>) {
    clear(s);
    line(s, 62, "CMF Lab", 240, ACCENT);
    let (text, colour) = describe(status);
    line(s, 96, text, 300, colour);
    for (row, (screen, label)) in ENTRIES.iter().enumerate() {
        pill(row).draw(s, label, "", pressed == Some(*screen));
    }
}

/// The connection in words, for every screen that shows it.
pub fn describe(status: Status) -> (&'static str, cmf_wp2_ui::Rgb) {
    match status {
        Status::Off => ("No phone paired", MUTED),
        Status::NoPhone => ("Phone not connected", WARNING),
        Status::Searching => ("Looking for the phone", MUTED),
        Status::Ready => ("Connected", ACCENT),
    }
}

#[cfg(test)]
pub(crate) fn centre_of(screen: Screen) -> (i32, i32) {
    let row = ENTRIES.iter().position(|e| e.0 == screen).unwrap();
    (cmf_wp2_ui::C, pill(row).y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::assert_on_the_panel;

    #[test]
    fn every_entry_can_be_tapped() {
        for (screen, _) in ENTRIES {
            let (x, y) = centre_of(screen);
            assert_eq!(entry_at(x, y), Some(screen));
        }
        assert_eq!(entry_at(5, 233), None);
    }

    #[test]
    fn everything_stays_on_the_round_panel() {
        assert_on_the_panel(|s| draw(s, Status::Searching, None));
    }
}
