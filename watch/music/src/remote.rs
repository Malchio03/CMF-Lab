//! What the remote knows and what it does about it. No drawing, no SDK calls.

use crate::text::Text;
use crate::view;
use cmflab_protocol::Frame;
use cmflab_protocol::v1::{ARTIST_MAX, Action, Message, Playback, PlayerState, TITLE_MAX};

/// How often the watch asks for a session while it has none.
pub const HELLO_EVERY_MS: u32 = 3000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    /// The last send failed: no phone app is listening.
    NoPhone,
    /// HELLO is on its way, WELCOME has not come yet.
    Waiting,
    /// The phone opened this session.
    Ready(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Previous,
    PlayPause,
    Next,
}

/// How `Api::send` answered. `Queued` does not mean the phone has it: only an ACK does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sent {
    Queued,
    QueueFull,
    NoPhone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    None,
    /// Queued for the phone; the next STATE tells what came of it.
    Requested(Action),
    Busy,
}

pub struct Remote {
    link: Link,
    greeted_at: Option<u32>,
    next_id: u16,
    playback: Playback,
    title: Text<TITLE_MAX>,
    artist: Text<ARTIST_MAX>,
    pressed: Option<Button>,
    notice: Notice,
    dirty: bool,
}

impl Default for Remote {
    fn default() -> Self {
        Self::new()
    }
}

impl Remote {
    pub const fn new() -> Self {
        Remote {
            link: Link::Waiting,
            greeted_at: None,
            next_id: 1,
            playback: Playback::None,
            title: Text::new(),
            artist: Text::new(),
            pressed: None,
            notice: Notice::None,
            dirty: true,
        }
    }

    pub fn link(&self) -> Link {
        self.link
    }

    pub fn player(&self) -> PlayerState<'_> {
        PlayerState { playback: self.playback, title: self.title.as_str(), artist: self.artist.as_str() }
    }

    pub fn pressed(&self) -> Option<Button> {
        self.pressed
    }

    pub fn notice(&self) -> Notice {
        self.notice
    }

    /// Whether the screen is out of date; asking clears the flag.
    pub fn take_dirty(&mut self) -> bool {
        core::mem::take(&mut self.dirty)
    }

    /// The app is on the screen again: redraw it, and look for the phone without waiting for the next HELLO.
    pub fn resumed(&mut self) {
        self.greeted_at = None;
        self.pressed = None;
        self.dirty = true;
    }

    /// The HELLO to send now, if one is due.
    pub fn greet(&mut self, now: u32) -> Option<Frame> {
        if self.next_greeting_in(now) != 0 {
            return None;
        }
        self.greeted_at = Some(now);
        Some(Message::Hello.encode())
    }

    /// Milliseconds until the next HELLO; `u32::MAX` while there is a session.
    pub fn next_greeting_in(&self, now: u32) -> u32 {
        match (self.link, self.greeted_at) {
            (Link::Ready(_), _) => u32::MAX,
            (_, None) => 0,
            // wrapping: the watch's millisecond clock starts again after 49 days
            (_, Some(at)) => HELLO_EVERY_MS.saturating_sub(now.wrapping_sub(at)),
        }
    }

    pub fn press(&mut self, x: i32, y: i32) {
        self.set_pressed(view::button_at(x, y));
    }

    /// The finger left the screen at (x, y). Lifting it outside the button it went down on cancels the tap.
    pub fn release(&mut self, x: i32, y: i32) -> Option<Frame> {
        let button = self.pressed?;
        self.set_pressed(None);
        if view::button_at(x, y) != Some(button) {
            return None;
        }
        let Link::Ready(session) = self.link else { return None };
        let action = match (button, self.playback) {
            (Button::Previous, _) => Action::Previous,
            (Button::Next, _) => Action::Next,
            (Button::PlayPause, Playback::Playing) => Action::Pause,
            (Button::PlayPause, _) => Action::Play,
        };
        let id = self.next_id;
        self.next_id = id.checked_add(1).unwrap_or(1); // 0 is not a command id
        self.set_notice(Notice::Requested(action));
        Some(Message::Command { session, id, action }.encode())
    }

    /// What became of the frame that `greet` or `release` just gave.
    pub fn sent(&mut self, sent: Sent) {
        match (sent, self.link) {
            (Sent::NoPhone, _) => {
                self.set_link(Link::NoPhone);
                self.set_notice(Notice::None);
            }
            (Sent::Queued, Link::NoPhone) => self.set_link(Link::Waiting),
            (Sent::QueueFull, Link::Ready(_)) => self.set_notice(Notice::Busy),
            _ => {}
        }
    }

    /// A message from the phone. Anything malformed, or from another session, is dropped.
    pub fn receive(&mut self, bytes: &[u8]) {
        match Message::decode(bytes) {
            Ok(Message::Welcome { session }) => {
                self.set_link(Link::Ready(session));
                self.set_notice(Notice::None);
            }
            Ok(Message::State { session, state }) if self.link == Link::Ready(session) => {
                self.playback = state.playback;
                self.title.set(state.title);
                self.artist.set(state.artist);
                self.notice = Notice::None;
                self.dirty = true;
            }
            _ => {}
        }
    }

    fn set_link(&mut self, link: Link) {
        self.dirty |= self.link != link;
        self.link = link;
    }

    fn set_notice(&mut self, notice: Notice) {
        self.dirty |= self.notice != notice;
        self.notice = notice;
    }

    fn set_pressed(&mut self, pressed: Option<Button>) {
        self.dirty |= self.pressed != pressed;
        self.pressed = pressed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SESSION: u32 = 0xA1;
    const OUTSIDE: (i32, i32) = (233, 60);

    fn state(session: u32, playback: Playback) -> Frame {
        Message::State { session, state: PlayerState { playback, title: "Title", artist: "Artist" } }.encode()
    }

    fn connected(playback: Playback) -> Remote {
        let mut remote = Remote::new();
        remote.receive(Message::Welcome { session: SESSION }.encode().as_bytes());
        remote.receive(state(SESSION, playback).as_bytes());
        remote
    }

    fn tap(remote: &mut Remote, button: Button) -> Option<Frame> {
        let (x, y) = view::centre_of(button);
        remote.press(x, y);
        remote.release(x, y)
    }

    fn sent_command(frame: Option<Frame>) -> (u32, u16, Action) {
        let frame = frame.expect("no command");
        match Message::decode(frame.as_bytes()) {
            Ok(Message::Command { session, id, action }) => (session, id, action),
            other => panic!("not a command: {other:?}"),
        }
    }

    #[test]
    fn hello_repeats_only_without_a_session() {
        let mut remote = Remote::new();
        assert!(remote.greet(1000).is_some());
        assert!(remote.greet(1000 + HELLO_EVERY_MS - 1).is_none());
        assert!(remote.greet(1000 + HELLO_EVERY_MS).is_some());

        remote.receive(Message::Welcome { session: SESSION }.encode().as_bytes());
        assert!(remote.greet(100_000).is_none());
        assert_eq!(remote.next_greeting_in(100_000), u32::MAX);
    }

    #[test]
    fn hello_survives_the_clock_wrapping() {
        let mut remote = Remote::new();
        assert!(remote.greet(u32::MAX - 100).is_some());
        assert_eq!(remote.next_greeting_in(99), HELLO_EVERY_MS - 200);
    }

    #[test]
    fn play_pause_follows_the_phone() {
        assert_eq!(sent_command(tap(&mut connected(Playback::Playing), Button::PlayPause)).2, Action::Pause);
        assert_eq!(sent_command(tap(&mut connected(Playback::Paused), Button::PlayPause)).2, Action::Play);
        assert_eq!(sent_command(tap(&mut connected(Playback::None), Button::PlayPause)).2, Action::Play);
    }

    #[test]
    fn every_command_has_its_own_id() {
        let mut remote = connected(Playback::Playing);
        assert_eq!(sent_command(tap(&mut remote, Button::Next)), (SESSION, 1, Action::Next));
        assert_eq!(sent_command(tap(&mut remote, Button::Next)), (SESSION, 2, Action::Next));

        remote.next_id = u16::MAX;
        assert_eq!(sent_command(tap(&mut remote, Button::Next)).1, u16::MAX);
        assert_eq!(sent_command(tap(&mut remote, Button::Next)).1, 1);
    }

    #[test]
    fn lifting_the_finger_elsewhere_cancels() {
        let mut remote = connected(Playback::Playing);
        let (x, y) = view::centre_of(Button::Next);
        remote.press(x, y);
        assert_eq!(remote.pressed(), Some(Button::Next));
        assert!(remote.release(OUTSIDE.0, OUTSIDE.1).is_none());
        assert_eq!(remote.pressed(), None);
    }

    #[test]
    fn no_session_no_command() {
        assert!(tap(&mut Remote::new(), Button::Next).is_none());
    }

    #[test]
    fn a_failed_send_ends_the_session() {
        let mut remote = connected(Playback::Playing);
        assert!(tap(&mut remote, Button::Next).is_some());
        remote.sent(Sent::NoPhone);
        assert_eq!(remote.link(), Link::NoPhone);
        assert!(tap(&mut remote, Button::Next).is_none(), "a command must not wait for the next connection");
    }

    #[test]
    fn a_full_queue_keeps_the_session() {
        let mut remote = connected(Playback::Playing);
        assert!(tap(&mut remote, Button::Next).is_some());
        remote.sent(Sent::QueueFull);
        assert_eq!((remote.link(), remote.notice()), (Link::Ready(SESSION), Notice::Busy));
    }

    #[test]
    fn state_from_another_session_is_dropped() {
        let mut remote = connected(Playback::Playing);
        remote.take_dirty();
        remote.receive(state(SESSION + 1, Playback::Paused).as_bytes());
        assert_eq!(remote.player().playback, Playback::Playing);
        assert!(!remote.take_dirty());
    }

    #[test]
    fn a_new_welcome_replaces_the_session() {
        let mut remote = connected(Playback::Playing);
        remote.receive(Message::Welcome { session: SESSION + 1 }.encode().as_bytes());
        assert_eq!(sent_command(tap(&mut remote, Button::Next)).0, SESSION + 1);
    }

    #[test]
    fn state_settles_the_notice() {
        let mut remote = connected(Playback::Playing);
        tap(&mut remote, Button::PlayPause);
        assert_eq!(remote.notice(), Notice::Requested(Action::Pause));
        remote.receive(state(SESSION, Playback::Paused).as_bytes());
        assert_eq!(remote.notice(), Notice::None);
    }

    #[test]
    fn garbage_changes_nothing() {
        let mut remote = connected(Playback::Playing);
        remote.take_dirty();
        remote.receive(b"");
        remote.receive(b"R1Q something else");
        remote.receive(&[0xFF; 128]);
        assert!(!remote.take_dirty());
    }
}
