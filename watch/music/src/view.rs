//! The screen of the music remote, drawn from a [`Remote`].

use crate::remote::{Button, Link, Notice, Remote};
use cmf_wp2_ui::{C, ONE, Rgb, SIZE, Surface, color, draw as shape, font};
use cmflab_protocol::v1::{Action, Playback};

const BACKGROUND: Rgb = color::BLACK;
const TEXT: Rgb = color::WHITE;
const MUTED: Rgb = Rgb(0x9A, 0xA4, 0xA0);
const BUTTON: Rgb = Rgb(0x26, 0x2C, 0x2A);
const ACCENT: Rgb = Rgb(0x7D, 0xE2, 0xC3);
const WARNING: Rgb = Rgb(0xF2, 0xB2, 0x5C);

const STATUS_Y: i32 = 72;
const TITLE_Y: i32 = 138;
const ARTIST_Y: i32 = 172;
const NOTICE_Y: i32 = 370;
/// Widest line of text; the round panel leaves about 420 px at the title's height.
const TEXT_W: i32 = 340;

struct Spot {
    button: Button,
    x: i32,
    y: i32,
    r: i32,
}

const SPOTS: [Spot; 3] = [
    Spot { button: Button::Previous, x: 105, y: 280, r: 42 },
    Spot { button: Button::PlayPause, x: C, y: 280, r: 58 },
    Spot { button: Button::Next, x: SIZE - 105, y: 280, r: 42 },
];

/// The button under a finger; its touch area is a little larger than what is drawn.
pub fn button_at(x: i32, y: i32) -> Option<Button> {
    const SLACK: i32 = 6;
    let hit = |s: &&Spot| (x - s.x).pow(2) + (y - s.y).pow(2) <= (s.r + SLACK).pow(2);
    SPOTS.iter().find(hit).map(|s| s.button)
}

pub fn draw(s: &mut impl Surface, remote: &Remote) {
    s.rect(0, 0, SIZE, SIZE, BACKGROUND.rgb565());

    let ready = matches!(remote.link(), Link::Ready(_));
    let (status, colour) = match remote.link() {
        Link::NoPhone => ("Phone not connected", WARNING),
        Link::Waiting => ("Looking for the phone", MUTED),
        Link::Ready(_) => ("Connected", ACCENT),
    };
    font::centre(s, C, STATUS_Y, status, colour.rgb565());

    if ready {
        let player = remote.player();
        let title = match (player.playback, player.title) {
            (Playback::None, _) => "Nothing playing",
            (_, "") => "Unknown title",
            (_, title) => title,
        };
        line(s, TITLE_Y, title, TEXT);
        if player.playback != Playback::None {
            line(s, ARTIST_Y, player.artist, MUTED);
        }
    }

    for spot in &SPOTS {
        draw_button(s, spot, remote, ready);
    }

    let notice = match remote.notice() {
        Notice::None => "",
        Notice::Busy => "Busy, try again",
        Notice::Requested(Action::Play) => "Play requested",
        Notice::Requested(Action::Pause) => "Pause requested",
        Notice::Requested(Action::Next) => "Next requested",
        Notice::Requested(Action::Previous) => "Previous requested",
    };
    font::centre(s, C, NOTICE_Y, notice, MUTED.rgb565());
}

/// One centred line; a text that does not fit ends in "…".
fn line(s: &mut impl Surface, y: i32, text: &str, colour: Rgb) {
    let width = font::width(text).min(TEXT_W);
    font::fitted(s, C - width / 2, y, text, TEXT_W, colour.rgb565());
}

fn draw_button(s: &mut impl Surface, spot: &Spot, remote: &Remote, ready: bool) {
    let main = spot.button == Button::PlayPause;
    let (mut fill, mut icon) = if main { (ACCENT, BACKGROUND) } else { (BUTTON, TEXT) };
    if !ready {
        (fill, icon) = (BUTTON.scale(ONE / 2), MUTED.scale(ONE / 2));
    } else if remote.pressed() == Some(spot.button) {
        fill = fill.mix(TEXT, ONE / 4);
    }
    shape::disc(s, spot.x, spot.y, spot.r, fill, BACKGROUND);

    let (x, y) = (spot.x, spot.y);
    match spot.button {
        Button::PlayPause if remote.player().playback == Playback::Playing => {
            shape::rrect(s, x - 18, y - 21, 12, 42, 3, icon, fill);
            shape::rrect(s, x + 6, y - 21, 12, 42, 3, icon, fill);
        }
        Button::PlayPause => triangle(s, x - 14, y, 38, 23, icon, fill),
        Button::Next => {
            triangle(s, x - 14, y, 22, 14, icon, fill);
            s.rect(x + 10, y - 14, 4, 29, icon.rgb565());
        }
        Button::Previous => {
            triangle(s, x + 14, y, -22, 14, icon, fill);
            s.rect(x - 14, y - 14, 4, 29, icon.rgb565());
        }
    }
}

/// A triangle with a vertical side at `x` and its tip `length` px away: to the right, or to the left if negative.
fn triangle(s: &mut impl Surface, x: i32, y: i32, length: i32, half: i32, colour: Rgb, under: Rgb) {
    for dy in -half..=half {
        let width = length.abs() * ONE * (half - dy.abs()) / half;
        let (whole, part) = (width / ONE, width % ONE);
        // the last pixel of the row is partly covered: blend it so the slanted edges look smooth
        let edge = under.mix(colour, part).rgb565();
        if length > 0 {
            s.rect(x, y + dy, whole, 1, colour.rgb565());
            s.rect(x + whole, y + dy, 1, 1, edge);
        } else {
            s.rect(x - whole, y + dy, whole, 1, colour.rgb565());
            s.rect(x - whole - 1, y + dy, 1, 1, edge);
        }
    }
}

#[cfg(test)]
pub(crate) fn centre_of(button: Button) -> (i32, i32) {
    let spot = SPOTS.iter().find(|s| s.button == button).unwrap();
    (spot.x, spot.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cmf_wp2_ui::Fb;
    use cmflab_protocol::v1::{Message, PlayerState};

    #[test]
    fn button_areas_do_not_overlap() {
        for (i, a) in SPOTS.iter().enumerate() {
            for b in &SPOTS[i + 1..] {
                let distance = (a.x - b.x).pow(2) + (a.y - b.y).pow(2);
                assert!(distance > (a.r + b.r + 12).pow(2), "{:?} and {:?}", a.button, b.button);
            }
        }
    }

    #[test]
    fn everything_stays_on_the_round_panel() {
        let wide = "W".repeat(64);
        let mut remote = Remote::new();
        remote.receive(Message::Welcome { session: 1 }.encode().as_bytes());
        let state = PlayerState { playback: Playback::Playing, title: &wide, artist: &wide };
        remote.receive(Message::State { session: 1, state }.encode().as_bytes());

        let mut pixels = vec![0u16; (SIZE * SIZE) as usize];
        let mut screen = Fb::new(&mut pixels);
        draw(&mut screen, &remote);
        for y in 0..SIZE {
            for x in 0..SIZE {
                let outside = (x - C).pow(2) + (y - C).pow(2) > C * C;
                assert!(!outside || screen.at(x, y) == BACKGROUND.rgb565(), "pixel at {x}, {y} is cut off");
            }
        }
    }
}
