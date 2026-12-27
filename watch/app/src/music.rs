//! The music screen: what the phone plays, and the buttons that control it.

use crate::launcher::describe;
use crate::link::{Link, Notice, Status};
use crate::ui::{ACCENT, BACKGROUND, BUTTON, MUTED, TEXT, clear, line};
use cmf_wp2_ui::{C, ONE, Rgb, SIZE, Surface, draw as shape};
use cmflab_protocol::{ARTIST_MAX, AckResult, Action, Control, Playback, PlayerId, PlayerState, TITLE_MAX, Text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Previous,
    PlayPause,
    Next,
}

/// The last state the phone sent.
pub struct Player {
    playback: Playback,
    title: Text<TITLE_MAX>,
    artist: Text<ARTIST_MAX>,
}

impl Player {
    pub const fn new() -> Self {
        Player { playback: Playback::None, title: Text::new(), artist: Text::new() }
    }

    pub fn set(&mut self, state: PlayerState) {
        self.playback = state.playback;
        self.title.set(state.title);
        self.artist.set(state.artist);
    }

    /// Play and pause depend on what the user sees, never on a toggle: see "Delivery rules" in the specification.
    pub fn action(&self, button: Button) -> Action {
        let control = match (button, self.playback) {
            (Button::Previous, _) => Control::Previous,
            (Button::Next, _) => Control::Next,
            (Button::PlayPause, Playback::Playing) => Control::Pause,
            (Button::PlayPause, _) => Control::Play,
        };
        Action::Music(PlayerId::Spotify, control)
    }
}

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

pub fn draw(s: &mut impl Surface, link: &Link, player: &Player, pressed: Option<Button>) {
    clear(s);
    let ready = link.status() == Status::Ready;
    let (status, colour) = describe(link.status());
    line(s, STATUS_Y, status, TEXT_W, colour);

    if ready {
        let title = match (player.playback, player.title.as_str()) {
            (Playback::None, _) => "Nothing playing",
            (_, "") => "Unknown title",
            (_, title) => title,
        };
        line(s, TITLE_Y, title, TEXT_W, TEXT);
        if player.playback != Playback::None {
            line(s, ARTIST_Y, player.artist.as_str(), TEXT_W, MUTED);
        }
    }

    for spot in &SPOTS {
        draw_button(s, spot, player.playback == Playback::Playing, ready, pressed == Some(spot.button));
    }

    let notice = match link.notice() {
        None | Some(Notice::Done(_)) => "",
        Some(Notice::Busy) => "Busy, try again",
        Some(Notice::Requested(action)) => match action {
            Action::Music(_, Control::Play) => "Play requested",
            Action::Music(_, Control::Pause) => "Pause requested",
            Action::Music(_, Control::Next) => "Next requested",
            Action::Music(_, Control::Previous) => "Previous requested",
            _ => "",
        },
        Some(Notice::Unknown(action)) => match action {
            Action::Music(_, Control::Play) => "Play: no answer",
            Action::Music(_, Control::Pause) => "Pause: no answer",
            Action::Music(_, Control::Next) => "Next: no answer",
            Action::Music(_, Control::Previous) => "Previous: no answer",
            _ => "",
        },
        Some(Notice::Refused(AckResult::NoTarget)) => "No player on the phone",
        Some(Notice::Refused(AckResult::Unsupported)) => "The player cannot do that",
        Some(Notice::Refused(_)) => "The phone could not do it",
    };
    line(s, NOTICE_Y, notice, 270, MUTED);
}

fn draw_button(s: &mut impl Surface, spot: &Spot, playing: bool, ready: bool, pressed: bool) {
    let main = spot.button == Button::PlayPause;
    let (mut fill, mut icon) = if main { (ACCENT, BACKGROUND) } else { (BUTTON, TEXT) };
    if !ready {
        (fill, icon) = (BUTTON.scale(ONE / 2), MUTED.scale(ONE / 2));
    } else if pressed {
        fill = fill.mix(TEXT, ONE / 4);
    }
    shape::disc(s, spot.x, spot.y, spot.r, fill, BACKGROUND);

    let (x, y) = (spot.x, spot.y);
    match spot.button {
        Button::PlayPause if playing => {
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
    use crate::ui::tests::assert_on_the_panel;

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
    fn play_pause_follows_what_the_screen_shows() {
        let mut player = Player::new();
        assert_eq!(player.action(Button::PlayPause), Action::Music(PlayerId::Spotify, Control::Play));
        player.set(PlayerState {
            playback: Playback::Playing,
            title: "",
            artist: "",
            ..PlayerState::none(PlayerId::Spotify)
        });
        assert_eq!(player.action(Button::PlayPause), Action::Music(PlayerId::Spotify, Control::Pause));
        player.set(PlayerState {
            playback: Playback::Paused,
            title: "",
            artist: "",
            ..PlayerState::none(PlayerId::Spotify)
        });
        assert_eq!(player.action(Button::PlayPause), Action::Music(PlayerId::Spotify, Control::Play));
    }

    #[test]
    fn everything_stays_on_the_round_panel() {
        let wide = "W".repeat(64);
        let mut player = Player::new();
        player.set(PlayerState {
            playback: Playback::Playing,
            title: &wide,
            artist: &wide,
            ..PlayerState::none(PlayerId::Spotify)
        });
        assert_on_the_panel(|s| draw(s, &Link::new(), &player, None));
    }
}
