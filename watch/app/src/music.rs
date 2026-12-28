//! A player on the phone: what it plays, the buttons that control it, and its volume.

use crate::cover::{self, Cover};
use crate::glyphs::{BODY, LARGE, PAUSE, PLAY, PREVIOUS, QUIETER, SPEAKER};
use crate::link::{Link, Notice, Status};
use crate::paint::Ink;
use crate::ui::{
    ACCENT, Area, BACKGROUND, BAR_HALF, BUTTON, Label, MUTED, TEXT, TRACK, WARNING, bar, clear, header, line, number,
    two_digits,
};
use crate::words;
use cmf_wp2_ui::{C, ONE, Rgb, SIZE, Surface, draw as shape};
use cmflab_protocol::{ARTIST_MAX, AckResult, Action, Control, Playback, PlayerId, PlayerState, TITLE_MAX, Text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Previous,
    PlayPause,
    Next,
    /// Opens the volume.
    Volume,
}

/// On the screen of the volume.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Less,
    More,
}

/// How much louder one tap or one click of the crown is.
const STEP: i32 = 5;
/// The crown gives many clicks in a row. The phone gets the level at which it rests.
const REST_MS: u32 = 250;

/// The last state the phone sent.
pub struct Player {
    id: PlayerId,
    /// Whether there was one at all.
    known: bool,
    playback: Playback,
    title: Text<TITLE_MAX>,
    artist: Text<ARTIST_MAX>,
    speed: u8,
    position: u16,
    duration: u16,
    /// When the phone gave the position.
    at: u32,
    /// As the phone told it.
    volume: Option<u8>,
    /// What the phone was asked for, until its answer is here.
    asked: Option<u8>,
    /// What the user turned since then, in percent. It counts from the volume that the phone has, not from an old one.
    turned: i32,
    /// When the crown has rested long enough.
    send_at: Option<u32>,
    /// Whether the phone told all this since the watch last asked.
    fresh: bool,
}

impl Player {
    pub const fn new(id: PlayerId) -> Self {
        Player {
            id,
            known: false,
            playback: Playback::None,
            title: Text::new(),
            artist: Text::new(),
            speed: 0,
            position: 0,
            duration: 0,
            at: 0,
            volume: None,
            asked: None,
            turned: 0,
            send_at: None,
            fresh: false,
        }
    }

    pub fn id(&self) -> PlayerId {
        self.id
    }

    /// Whether there is something with a position.
    pub fn has_track(&self) -> bool {
        self.known && self.playback != Playback::None
    }

    /// The phone has to tell everything again. What the user turned before is no longer their wish.
    pub fn outdate(&mut self) {
        (self.asked, self.turned, self.send_at, self.fresh) = (None, 0, None, false);
    }

    /// Whether the state is about this player. `waiting`: a command is on its way, so this is not the answer to it yet.
    pub fn set(&mut self, state: PlayerState, waiting: bool, now: u32) -> bool {
        if state.player != self.id {
            return false;
        }
        (self.known, self.fresh) = (true, true);
        self.playback = state.playback;
        self.title.set(state.title);
        self.artist.set(state.artist);
        (self.speed, self.position, self.duration, self.at) = (state.speed, state.position, state.duration, now);
        self.volume = state.volume;
        if !waiting {
            self.asked = None;
        }
        true
    }

    /// Play and pause depend on what the user sees, never on a toggle: see "Delivery rules" in the specification.
    pub fn action(&self, button: Button) -> Option<Action> {
        let control = match (button, self.playback) {
            (Button::Previous, _) => Control::Previous,
            (Button::Next, _) => Control::Next,
            (Button::PlayPause, Playback::Playing) => Control::Pause,
            (Button::PlayPause, _) => Control::Play,
            (Button::Volume, _) => return None,
        };
        Some(Action::Music(self.id, control))
    }

    /// Seconds. The phone tells a position only when it jumps, so it moves on here.
    pub fn position(&self, now: u32) -> u32 {
        let position = u32::from(self.position) + self.played(now) / 10_000;
        position.min(if self.duration == 0 { u16::MAX } else { self.duration }.into())
    }

    /// Milliseconds until the position is another one.
    pub fn next_in(&self, now: u32) -> u32 {
        if self.speed == 0 || (self.duration > 0 && self.position(now) >= self.duration.into()) {
            return u32::MAX;
        }
        (10_000 - self.played(now) % 10_000).div_ceil(self.speed.into())
    }

    /// Tenths of a millisecond of the track since the phone gave the position. It stops growing where 32 bits end:
    /// after days, or hours at the highest speed.
    fn played(&self, now: u32) -> u32 {
        now.wrapping_sub(self.at).saturating_mul(self.speed.into())
    }

    /// What to show as title and artist.
    fn words(&self) -> (&str, &str) {
        if self.playback == Playback::None {
            return (words::NOTHING_PLAYING, words::START_ON_PHONE);
        }
        let title = if self.title.as_str().is_empty() { words::NO_TITLE } else { self.title.as_str() };
        (title, self.artist.as_str())
    }

    pub fn level(&self) -> Option<u8> {
        let level = i32::from(self.asked.or(self.volume)?) + self.turned;
        Some(level.clamp(0, 100) as u8)
    }

    /// Whether the level is another one now.
    pub fn turn_volume(&mut self, steps: i32, now: u32) -> bool {
        let Some(level) = self.level() else { return false };
        let new = (i32::from(level) + STEP * steps).clamp(0, 100);
        if new == level.into() {
            return false;
        }
        self.turned += new - i32::from(level);
        self.send_at = Some(now.wrapping_add(REST_MS));
        true
    }

    /// The level to send, once the crown rests.
    pub fn volume_due(&mut self, now: u32) -> Option<Action> {
        if self.volume_due_in(now) > 0 {
            return None;
        }
        let level = self.level()?;
        (self.asked, self.turned, self.send_at) = (Some(level), 0, None);
        Some(Action::Volume(self.id, level))
    }

    /// The level never left the watch.
    pub fn volume_not_sent(&mut self) {
        self.asked = None;
    }

    pub fn volume_due_in(&self, now: u32) -> u32 {
        self.send_at.filter(|_| self.fresh).map_or(u32::MAX, |at| (at.wrapping_sub(now) as i32).max(0) as u32)
    }
}

pub fn name(id: PlayerId) -> &'static str {
    match id {
        PlayerId::Spotify => words::SPOTIFY,
        PlayerId::Metrolist => words::METROLIST,
    }
}

const TITLE_Y: i32 = 116;
const ARTIST_Y: i32 = 164;
const BAR_Y: i32 = 206;
const TIMES_Y: i32 = 234;
const BUTTONS_Y: i32 = 304;
const VOLUME: Area = Area { x: C, y: 392, w: 220, h: 56 };
const DOTS_Y: i32 = 440;
/// Widest line of text; the round panel leaves about 380 px at the title's height.
const TEXT_W: i32 = 350;

struct Spot<T> {
    what: T,
    x: i32,
    r: i32,
}

const SPOTS: [Spot<Button>; 3] = [
    Spot { what: Button::Previous, x: 110, r: 44 },
    Spot { what: Button::PlayPause, x: C, r: 50 },
    Spot { what: Button::Next, x: SIZE - 110, r: 44 },
];

const STEPS: [Spot<Step>; 2] =
    [Spot { what: Step::Less, x: C - 90, r: 46 }, Spot { what: Step::More, x: C + 90, r: 46 }];

/// The round button under a finger; its touch area is a little larger than what is drawn.
fn hit<T: Copy>(spots: &[Spot<T>], x: i32, y: i32) -> Option<T> {
    const SLACK: i32 = 8;
    spots.iter().find(|s| (x - s.x).pow(2) + (y - BUTTONS_Y).pow(2) <= (s.r + SLACK).pow(2)).map(|s| s.what)
}

pub fn button_at(link: &Link, player: &Player, x: i32, y: i32) -> Option<Button> {
    let volume = VOLUME.contains(x, y) && offers_volume(link, player);
    hit(&SPOTS, x, y).or(volume.then_some(Button::Volume))
}

/// Without a volume, or somebody to tell it to, there is no way to it. A notice only covers its button for a moment.
fn offers_volume(link: &Link, player: &Player) -> bool {
    link.status() == Status::Ready && player.volume.is_some()
}

fn is_control(action: &Action, player: &Player) -> bool {
    matches!(action, Action::Music(id, _) if *id == player.id)
}

pub fn step_at(x: i32, y: i32) -> Option<Step> {
    hit(&STEPS, x, y)
}

/// Whether a finger is on the words about the track. They lead to its cover, as a swipe does.
pub fn is_track(y: i32) -> bool {
    (TITLE_Y - 40..BAR_Y - 16).contains(&y)
}

/// Which of the two sides of a player this is: its buttons, or the cover.
fn draw_dots(s: &mut impl Surface, side: usize) {
    for (at, x) in [C - 9, C + 9].into_iter().enumerate() {
        shape::disc(s, x, DOTS_Y, 4, if at == side { TEXT } else { TRACK }, BACKGROUND);
    }
}

pub fn draw_cover(s: &mut impl Surface, link: &Link, player: &Player, cover: &mut Cover) {
    clear(s);
    header(s, link.status(), name(player.id));
    cover.draw(s);
    if link.status() == Status::Ready && player.known {
        let (title, artist) = player.words();
        line(s, cover::BOTTOM + 28, title, TEXT_W - 30, TEXT);
        line(s, cover::BOTTOM + 56, artist, 280, MUTED);
    }
    draw_dots(s, 1);
}

/// `covers`: whether there is another side.
pub fn draw(s: &mut impl Surface, link: &Link, player: &Player, covers: bool, pressed: Option<Button>, now: u32) {
    clear(s);
    header(s, link.status(), name(player.id));
    let ready = link.status() == Status::Ready;
    if ready && player.known {
        draw_track(s, player, now);
    }
    for spot in &SPOTS {
        draw_button(s, spot, player.playback == Playback::Playing, ready, pressed == Some(spot.what));
    }
    if covers {
        draw_dots(s, 0);
    }
    if let Some((notice, colour)) = notice(link, |action| is_control(action, player)) {
        line(s, VOLUME.y, notice, 300, colour);
    } else if offers_volume(link, player) {
        let ink = Ink(if pressed == Some(Button::Volume) { TEXT } else { MUTED }, BACKGROUND);
        SPEAKER.centred(s, C - 44, VOLUME.y, Ink(TEXT, BACKGROUND));
        BODY.draw(s, C - 20, VOLUME.y, words::VOLUME, ink);
    }
}

fn draw_track(s: &mut impl Surface, player: &Player, now: u32) {
    let (title, artist) = player.words();
    line(s, ARTIST_Y, artist, TEXT_W, MUTED);
    if player.playback == Playback::None {
        line(s, TITLE_Y, title, TEXT_W, TEXT);
        return;
    }
    if LARGE.has(title) && LARGE.width(title) <= TEXT_W {
        LARGE.line(s, TITLE_Y, title, TEXT_W, Ink(TEXT, BACKGROUND));
    } else {
        // smaller, but all of it
        let mut lines = [""; 2];
        let count = BODY.wrap(title, TEXT_W - 30, &mut lines);
        for (row, text) in lines[..count].iter().enumerate() {
            line(s, TITLE_Y - 14 * (count as i32 - 1) + 28 * row as i32, text, TEXT_W - 30, TEXT);
        }
    }
    draw_progress(s, player, now);
}

/// Only what changes every second.
pub fn draw_progress(s: &mut impl Surface, player: &Player, now: u32) {
    let position = player.position(now);
    s.rect(C - BAR_HALF, TIMES_Y - 11, 2 * BAR_HALF, 25, BACKGROUND.rgb565());
    let ink = Ink(MUTED, BACKGROUND);
    BODY.draw(s, C - BAR_HALF, TIMES_Y, time(position).as_str(), ink);
    if player.duration > 0 {
        bar(s, BAR_Y, position as i32, player.duration.into(), player.speed > 0);
        let end = time(player.duration.into());
        BODY.draw(s, C + BAR_HALF - BODY.width(end.as_str()), TIMES_Y, end.as_str(), ink);
    }
}

/// As 3:05 or 1:02:03.
fn time(seconds: u32) -> Label {
    let mut text = Text::new();
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    if hours > 0 {
        number(&mut text, hours);
        text.push(":");
        two_digits(&mut text, minutes);
    } else {
        number(&mut text, minutes);
    }
    text.push(":");
    two_digits(&mut text, seconds % 60);
    text
}

fn notice(link: &Link, about: impl FnOnce(&Action) -> bool) -> Option<(&'static str, Rgb)> {
    Some(match link.notice(about)? {
        Notice::Done => return None,
        Notice::Requested => (words::REQUESTED, MUTED),
        Notice::Busy => (words::BUSY, WARNING),
        Notice::Unknown => (words::NO_ANSWER, WARNING),
        Notice::Refused(AckResult::NoTarget) => (words::NO_PLAYER, WARNING),
        Notice::Refused(AckResult::Unsupported) => (words::NOT_OFFERED, WARNING),
        Notice::Refused(_) => (words::FAILED, WARNING),
    })
}

pub fn draw_volume(s: &mut impl Surface, link: &Link, player: &Player, pressed: Option<Step>) {
    clear(s);
    header(s, link.status(), words::VOLUME);
    let ready = link.status() == Status::Ready;
    match player.level() {
        Some(level) => {
            let mut text = Text::new();
            number(&mut text, level.into());
            text.push(" %");
            LARGE.line(s, 140, text.as_str(), TEXT_W, Ink(TEXT, BACKGROUND));
            bar(s, BAR_Y, level.into(), 100, false);
        }
        None if ready && player.known => line(s, 140, words::VOLUME_FIXED, TEXT_W, MUTED),
        None => {}
    }
    for spot in &STEPS {
        let (x, r) = (spot.x, spot.r);
        let on = ready && player.volume.is_some();
        let fill = if pressed == Some(spot.what) { BUTTON.mix(TEXT, ONE / 4) } else { BUTTON };
        let sign = if on { TEXT } else { MUTED.scale(ONE / 2) };
        shape::disc(s, x, BUTTONS_Y, r, fill, BACKGROUND);
        QUIETER.centred(s, x, BUTTONS_Y, Ink(sign, fill));
        if spot.what == Step::More {
            shape::rrect(s, x + 16, BUTTONS_Y - 11, 6, 22, 3, sign, fill); // makes a plus of the minus
        }
    }
    let about = |action: &Action| matches!(action, Action::Volume(id, _) if *id == player.id);
    match notice(link, about) {
        // the level shows that it was asked for
        Some((text, colour)) if text != words::REQUESTED => line(s, VOLUME.y, text, 300, colour),
        _ => line(s, VOLUME.y, name(player.id), 300, MUTED),
    }
}

fn draw_button(s: &mut impl Surface, spot: &Spot<Button>, playing: bool, ready: bool, pressed: bool) {
    let main = spot.what == Button::PlayPause;
    let (mut fill, mut icon) = if main { (ACCENT, BACKGROUND) } else { (BACKGROUND, TEXT) };
    if !ready {
        (fill, icon) = (if main { BUTTON } else { BACKGROUND }, MUTED.scale(ONE / 2));
    } else if pressed {
        fill = fill.mix(TEXT, ONE / 4);
    }
    if fill != BACKGROUND {
        shape::disc(s, spot.x, BUTTONS_Y, spot.r, fill, BACKGROUND);
    }

    let (x, y, ink) = (spot.x, BUTTONS_Y, Ink(icon, fill));
    match spot.what {
        Button::PlayPause if playing => PAUSE.centred(s, x, y, ink),
        // a triangle looks centred when its middle is a little to the right
        Button::PlayPause => PLAY.centred(s, x + 4, y, ink),
        Button::Next => PREVIOUS.mirrored(s, x, y, ink),
        Button::Previous => PREVIOUS.centred(s, x, y, ink),
        Button::Volume => {}
    }
}

#[cfg(test)]
pub(crate) fn centre_of(button: Button) -> (i32, i32) {
    SPOTS.iter().find(|s| s.what == button).map_or((VOLUME.x, VOLUME.y), |s| (s.x, BUTTONS_Y))
}

#[cfg(test)]
pub(crate) fn step_centre(step: Step) -> (i32, i32) {
    (STEPS.iter().find(|s| s.what == step).unwrap().x, BUTTONS_Y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::tests::ready;
    use crate::ui::tests::assert_on_the_panel;

    const SPOTIFY: PlayerId = PlayerId::Spotify;

    fn state(playback: Playback) -> PlayerState<'static> {
        PlayerState { playback, volume: Some(40), speed: 10, position: 84, duration: 210, ..PlayerState::none(SPOTIFY) }
    }

    fn player(state: PlayerState) -> Player {
        let mut player = Player::new(SPOTIFY);
        assert!(player.set(state, false, 1000));
        player
    }

    #[test]
    fn button_areas_do_not_overlap() {
        for (i, a) in SPOTS.iter().enumerate() {
            for b in &SPOTS[i + 1..] {
                assert!((a.x - b.x).abs() > a.r + b.r + 16, "{:?} and {:?}", a.what, b.what);
            }
            assert!(BUTTONS_Y + a.r + 8 <= VOLUME.y - VOLUME.h / 2 + 2, "{:?} and the volume", a.what);
        }
    }

    #[test]
    fn play_pause_follows_what_the_screen_shows() {
        let action = |player: &Player| player.action(Button::PlayPause);
        assert_eq!(action(&Player::new(SPOTIFY)), Some(Action::Music(SPOTIFY, Control::Play)));
        assert_eq!(action(&player(state(Playback::Playing))), Some(Action::Music(SPOTIFY, Control::Pause)));
        assert_eq!(action(&player(state(Playback::Paused))), Some(Action::Music(SPOTIFY, Control::Play)));
    }

    #[test]
    fn the_state_of_the_other_player_is_not_shown() {
        let mut player = Player::new(PlayerId::Metrolist);
        assert!(!player.set(state(Playback::Playing), false, 0));
        assert!(!player.known);
    }

    #[test]
    fn the_position_moves_on_and_stops_at_the_end() {
        let track = player(state(Playback::Playing));
        assert_eq!((track.position(1000), track.next_in(1000)), (84, 1000));
        assert_eq!((track.position(3400), track.next_in(3400)), (86, 600));
        assert_eq!((track.position(900_000), track.next_in(900_000)), (210, u32::MAX));
        let fast = player(PlayerState { speed: 15, ..state(Playback::Playing) });
        assert_eq!(fast.position(1000 + 10_000), 99);
        assert_eq!(fast.position(1000 + fast.next_in(1000)), 85);
        let paused = player(PlayerState { speed: 0, ..state(Playback::Paused) });
        assert_eq!((paused.position(60_000), paused.next_in(60_000)), (84, u32::MAX));
        let live = player(PlayerState { duration: 0, ..state(Playback::Playing) });
        assert_eq!((live.position(9000), live.next_in(9000)), (92, 1000), "a live stream has no end, but a time");
    }

    #[test]
    fn many_clicks_of_the_crown_are_one_command() {
        let mut player = player(state(Playback::Playing));
        assert_eq!(player.volume_due(1000), None);
        for click in 0..5 {
            assert!(player.turn_volume(1, 1000 + 50 * click));
            assert_eq!(player.volume_due(1000 + 50 * click), None);
        }
        assert_eq!((player.level(), player.volume_due_in(1200)), (Some(65), REST_MS));
        player.set(state(Playback::Playing), false, 1300);
        assert_eq!(player.level(), Some(65), "news about the track must not undo what the user turns");
        assert_eq!(player.volume_due(1200 + REST_MS), Some(Action::Volume(SPOTIFY, 65)));
        assert_eq!(player.volume_due(9999), None, "once");
        player.set(PlayerState { volume: Some(67), ..state(Playback::Playing) }, false, 2000);
        assert_eq!(player.level(), Some(67), "the phone has the last word");
    }

    #[test]
    fn what_the_user_turned_meanwhile_counts_from_the_answer() {
        let at = |volume| PlayerState { volume: Some(volume), ..state(Playback::Playing) };
        let mut player = player(at(29));
        player.turn_volume(1, 1000);
        assert_eq!(player.volume_due(1250), Some(Action::Volume(SPOTIFY, 34)));
        player.turn_volume(1, 1280);
        player.set(at(29), true, 1300);
        assert_eq!(player.level(), Some(39), "this was on its way before the command");
        player.set(at(43), false, 1550); // a phone with 7 steps
        assert_eq!((player.level(), player.volume_due(1550)), (Some(48), Some(Action::Volume(SPOTIFY, 48))));
    }

    #[test]
    fn the_crown_counts_from_the_volume_of_the_phone_not_from_an_old_one() {
        let mut player = player(PlayerState { volume: Some(80), ..state(Playback::Playing) });
        player.outdate();
        assert!(player.turn_volume(-1, 0));
        assert_eq!((player.volume_due(500), player.volume_due_in(500)), (None, u32::MAX), "80 may be long ago");
        player.set(PlayerState { volume: Some(20), ..state(Playback::Playing) }, false, 600);
        assert_eq!(player.volume_due(600), Some(Action::Volume(SPOTIFY, 15)));
    }

    #[test]
    fn the_volume_stays_between_its_ends_and_can_be_fixed() {
        let mut loud = player(PlayerState { volume: Some(98), ..state(Playback::Playing) });
        assert!(loud.turn_volume(1, 0));
        assert_eq!(loud.level(), Some(100));
        assert!(!loud.turn_volume(1, 0));
        let mut fixed = player(PlayerState { volume: None, ..state(Playback::Playing) });
        assert!(!fixed.turn_volume(1, 0));
        assert_eq!((fixed.level(), fixed.volume_due(9999)), (None, None));
    }

    #[test]
    fn times_are_short() {
        for (seconds, text) in [(0, "0:00"), (84, "1:24"), (3600, "1:00:00"), (65535, "18:12:15")] {
            assert_eq!(time(seconds).as_str(), text);
        }
    }

    #[test]
    fn everything_stays_on_the_round_panel() {
        let (link, wide) = (ready(), "W".repeat(64));
        for (title, artist) in [(wide.as_str(), wide.as_str()), ("Luci della sera", "Studio Aurora"), ("", "")] {
            let track = PlayerState { title, artist, duration: 65535, volume: Some(100), ..state(Playback::Playing) };
            for button in [Button::Previous, Button::PlayPause, Button::Next, Button::Volume] {
                assert_on_the_panel(|s| draw(s, &link, &player(track), true, Some(button), 0));
            }
            assert_on_the_panel(|s| draw_cover(s, &link, &player(track), &mut Cover::new()));
            assert_on_the_panel(|s| draw_volume(s, &link, &player(track), Some(Step::More)));
        }
        assert_on_the_panel(|s| draw(s, &Link::new(), &Player::new(SPOTIFY), true, None, 0));
        assert_on_the_panel(|s| draw(s, &link, &player(state(Playback::None)), false, None, 0));
        assert_on_the_panel(|s| draw_volume(s, &Link::new(), &Player::new(SPOTIFY), None));
    }
}
