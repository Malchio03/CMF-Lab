//! The whole app without the watch: which screen is shown, what a touch does, what has to be sent or saved.

use crate::chats::{self, Change, Chats, Way};
use crate::cover::Cover;
use crate::keyboard::{self, Draft};
use crate::launcher::{self, Touch};
use crate::link::{self, Link, Notice, Sent, Status};
use crate::map::{self, Map};
use crate::music::{self, Player};
use crate::pairing::{self, Entry, Key};
use crate::settings::{self, Item, Phone};
use crate::store::{self, Pairing, Store};
use crate::ui::{Label, is_header, two_digits};
use cmf_wp2_ui::Surface;
use cmflab_protocol::{Action, Frame, Message, PlayerId, Text, Topic};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Launcher,
    Pairing,
    Music(PlayerId),
    Volume(PlayerId),
    /// The picture of the track, on the other side of its player.
    Cover(PlayerId),
    /// The list of chats.
    Messages,
    Chat,
    /// The replies to choose from.
    Replies,
    /// The keypad.
    Write,
    Map,
    Settings,
}

/// Something that can be tapped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    /// The header of every screen but the first.
    Back,
    Home(Touch),
    Key(Key),
    Music(music::Button),
    /// The words about the track.
    Track,
    Volume(music::Step),
    /// By its number: the list can move under the finger.
    Chat(u16),
    Way(Way),
    Answer(usize),
    Letter(keyboard::Key),
    EndTrip,
    Setting(Item),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// The finger touched the screen, or moved on it.
    Down(i32, i32),
    Move(i32, i32),
    /// The finger left. The SDK warns that the position in this event is not reliable, so it has none here.
    Up,
    /// The crown was turned by one click: 1 or -1.
    Turn(i32),
    /// The crown was pressed, or the user swiped right.
    Back,
    Hidden,
    Shown,
}

/// The time of day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl Clock {
    pub fn after(self, minutes: u16) -> Clock {
        let sum = u32::from(self.hour) * 60 + u32::from(self.minute) + u32::from(minutes);
        Clock { hour: (sum / 60 % 24) as u8, minute: (sum % 60) as u8, ..self }
    }

    pub fn write(self, text: &mut Label) {
        two_digits(text, self.hour.into());
        text.push(":");
        two_digits(text, self.minute.into());
    }

    fn minute_ends_in(self) -> u32 {
        60_000 - 1000 * u32::from(self.second.min(59))
    }
}

pub struct App {
    screen: Screen,
    /// Marked on the first screen: what was open last, or what the crown chose.
    marked: Screen,
    store: Store,
    link: Link,
    clock: Option<Clock>,
    /// Whether the first screen has to show the time, because nobody else does.
    own_time: bool,
    player: Player,
    /// The second that the music screen shows.
    shown_second: u32,
    cover: Cover,
    chats: Chats,
    draft: Draft,
    map: Map,
    entry: Entry,
    pressed: Option<Target>,
    /// Where the finger came down, while it can still become a swipe.
    touched: Option<(i32, i32)>,
    /// Tapped once. What cannot be taken back needs a second tap.
    confirm: Option<Target>,
    /// The chat that is being answered is gone.
    chat_gone: bool,
    visible: bool,
    save_due: bool,
    storage_failed: bool,
    dirty: bool,
    tapped: bool,
    over: bool,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    /// Before [`App::start`]. A constant, so that it can be put in place without passing through the stack.
    pub const fn new() -> Self {
        App {
            screen: Screen::Launcher,
            marked: Screen::Messages,
            store: Store::new(),
            link: Link::new(),
            clock: None,
            own_time: false,
            player: Player::new(PlayerId::Spotify),
            shown_second: 0,
            cover: Cover::new(),
            chats: Chats::new(),
            draft: Draft::new(0),
            map: Map::new(),
            entry: Entry::new(),
            pressed: None,
            touched: None,
            confirm: None,
            chat_gone: false,
            visible: true,
            save_due: false,
            storage_failed: false,
            dirty: true,
            tapped: false,
            over: false,
        }
    }

    /// `stored` is what [`App::to_save`] gave in an earlier run; `None` if it could not be read.
    pub fn start(&mut self, stored: Option<&[u8]>) {
        self.storage_failed = stored.is_none();
        self.store = stored.map_or(Store::new(), Store::read);
        // Every start has its own epoch. The link starts when the new one is safely stored: see `saved`.
        if let Some(pairing) = self.store.pairing.take() {
            self.store.pairing = pairing.epoch.checked_add(1).map(|epoch| Pairing { epoch, ..pairing });
        }
        self.save_due = self.store.pairing.is_some();
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    pub fn is_over(&self) -> bool {
        self.over
    }

    pub fn stay_on(&self) -> bool {
        self.store.settings.stay_on
    }

    pub fn set_own_time(&mut self, own: bool) {
        self.own_time = own;
    }

    /// Where to keep the picture of a track. Without it the app shows none.
    pub fn set_cover_store(&mut self, store: &'static mut [u8]) {
        self.cover.set_store(store);
    }

    /// The time, as often as the caller likes; `None` if the watch does not know it.
    pub fn set_clock(&mut self, clock: Option<Clock>) {
        let minute = |clock: Option<Clock>| clock.map(|c| (c.hour, c.minute));
        self.dirty |= self.shows_clock() && minute(clock) != minute(self.clock);
        self.clock = clock;
    }

    fn shows_clock(&self) -> bool {
        self.screen == Screen::Map || (self.own_time && self.screen == Screen::Launcher)
    }

    /// Whether to redraw; asking clears the flag. A hidden app never draws.
    pub fn take_dirty(&mut self) -> bool {
        let changed = self.link.take_changed();
        self.dirty |= changed;
        self.visible && core::mem::take(&mut self.dirty)
    }

    /// Whether only the position in the track is another one, or there is more of its cover: see [`App::draw_progress`].
    pub fn take_progress(&mut self, now: u32) -> bool {
        if matches!(self.screen, Screen::Cover(_)) {
            return self.visible && self.cover.is_behind();
        }
        self.visible && self.plays() && self.player.position(now) != self.shown_second
    }

    fn plays(&self) -> bool {
        matches!(self.screen, Screen::Music(_)) && self.player.has_track() && self.link.status() == Status::Ready
    }

    /// Whether to give the user a tick for a tap; asking clears the flag.
    pub fn take_tap(&mut self) -> bool {
        core::mem::take(&mut self.tapped) && self.store.settings.vibrate
    }

    pub fn input(&mut self, input: Input, now: u32) {
        match input {
            Input::Down(x, y) => {
                self.draft.settle(now); // the finger means what it saw when it came down
                self.touched = Some((x, y));
                self.press(self.target_at(x, y));
            }
            Input::Move(x, y) if self.is_swipe_left(x, y) => {
                if let Screen::Music(player) = self.screen {
                    self.open(Screen::Cover(player));
                }
            }
            // leaving what was touched cancels it for good, also when the finger comes back
            Input::Move(x, y) if self.pressed != self.target_at(x, y) => self.press(None),
            Input::Move(..) => {}
            Input::Up => {
                if let Some(target) = self.pressed {
                    self.press(None);
                    self.tapped = true;
                    self.tap(target, now);
                }
            }
            Input::Turn(clicks) => self.turn(clicks, now),
            Input::Back => {
                self.press(None); // a swipe that began on a button is not a tap
                self.back();
            }
            Input::Hidden => {
                self.press(None);
                self.confirm = None;
                self.visible = false;
            }
            Input::Shown => {
                self.visible = true;
                self.dirty = true;
                self.map = Map::new(); // the user has walked on since
                self.player.outdate();
                self.link.resumed(now);
            }
        }
    }

    /// To the left: the other way is the watch's own gesture for going back.
    fn is_swipe_left(&self, x: i32, y: i32) -> bool {
        self.cover.is_possible() && self.touched.is_some_and(|(from, at)| from - x > 60 && (y - at).abs() < 60)
    }

    fn back(&mut self) {
        match self.screen {
            Screen::Launcher => self.over = true,
            Screen::Pairing => self.open(Screen::Settings),
            Screen::Volume(player) | Screen::Cover(player) => self.open(Screen::Music(player)),
            Screen::Chat => self.open(Screen::Messages),
            Screen::Write if self.chat_gone => self.open(Screen::Messages),
            Screen::Replies | Screen::Write => self.open(Screen::Chat),
            Screen::Music(_) | Screen::Messages | Screen::Map | Screen::Settings => self.open(Screen::Launcher),
        }
    }

    fn turn(&mut self, clicks: i32, now: u32) {
        match self.screen {
            Screen::Launcher => {
                let marked = launcher::turned(self.marked, clicks);
                self.dirty |= marked != self.marked;
                self.marked = marked;
            }
            Screen::Music(player) if self.link.status() == Status::Ready => {
                if self.player.turn_volume(clicks, now) {
                    self.open(Screen::Volume(player)); // where the user sees what the crown does
                }
            }
            Screen::Volume(_) => self.change_volume(clicks, now),
            Screen::Messages if self.link.status() == Status::Ready && self.chats.turn_list(clicks) => {
                self.link.show(self.chats.list_topic());
                self.dirty = true;
            }
            Screen::Chat if self.link.status() == Status::Ready && self.chats.turn_text(clicks) => {
                self.link.show(self.chats.chat_topic());
                self.dirty = true;
            }
            _ => {}
        }
    }

    fn change_volume(&mut self, steps: i32, now: u32) {
        if self.link.status() == Status::Ready {
            self.dirty |= self.player.turn_volume(steps, now);
        }
    }

    /// The next frame to send; [`App::sent`] must follow. A hidden app sends nothing.
    pub fn next_frame(&mut self, now: u32) -> Option<Frame> {
        if !self.visible {
            return None;
        }
        if !self.is_on_a_key() {
            self.dirty |= self.draft.settle(now);
        }
        self.outdate_player();
        // one at a time: the next level counts from what the phone made of the last one
        if !self.link.is_waiting()
            && let Some(volume) = self.player.volume_due(now)
        {
            self.link.command(volume);
        }
        self.link.next_frame(now)
    }

    pub fn sent(&mut self, sent: Sent, now: u32) {
        if sent == Sent::QueueFull {
            self.player.volume_not_sent();
        }
        self.link.sent(sent, now);
    }

    /// Whether the finger is on the keypad: its keys must not change now.
    fn is_on_a_key(&self) -> bool {
        matches!(self.pressed, Some(Target::Letter(_)))
    }

    /// Without a session nobody tells what happens to the player.
    fn outdate_player(&mut self) {
        if self.link.status() != Status::Ready {
            self.player.outdate();
        }
    }

    pub fn receive(&mut self, bytes: &[u8], now: u32) {
        self.outdate_player();
        let Some(plain) = self.link.receive(bytes, now) else {
            // The messenger has the reply. Until then it stays on the keypad: writing it again would take a while.
            let draft = Action::Reply { chat: self.draft.chat, text: Text::of(self.draft.text()) };
            if self.link.notice(|action| *action == draft) == Some(Notice::Done) {
                self.draft = Draft::new(self.draft.chat);
            }
            return;
        };
        match Message::decode(plain.as_bytes()) {
            Ok(Message::Player(state)) => {
                if !self.player.set(state, self.link.is_waiting(), now) {
                    return;
                }
            }
            Ok(message @ (Message::NoCover | Message::Cover { .. })) => {
                let other = self.cover.take(&message);
                if let Screen::Cover(player) = self.screen {
                    self.link.show(Topic::Cover { player, part: self.cover.wanted() });
                }
                if !other {
                    return;
                }
            }
            Ok(message @ (Message::Directions(_) | Message::Map { .. })) => {
                if !self.map.take(&message) {
                    return;
                }
                if !self.map.is_trip() || self.map.is_starting() {
                    self.confirm = None; // it was about another trip
                }
            }
            Ok(message) => match self.chats.take(&message) {
                Change::Nothing => return,
                Change::Content => {
                    self.chat_gone = false;
                    // a finger that is down was put on something else
                    if matches!(message, Message::Replies(_)) && self.screen == Screen::Replies {
                        self.press(None);
                    }
                }
                Change::Gone => match self.screen {
                    Screen::Chat | Screen::Replies => self.open(Screen::Messages),
                    // the user looks at what they write: say it there, and do not throw it away
                    Screen::Write => self.chat_gone = true,
                    _ => {}
                },
            },
            Err(_) => return,
        }
        self.dirty = true;
    }

    /// Milliseconds the app can sleep if nothing happens.
    pub fn sleep(&self, now: u32) -> u32 {
        if !self.visible {
            return u32::MAX;
        }
        let clock = self.clock.filter(|_| self.shows_clock()).map_or(u32::MAX, Clock::minute_ends_in);
        let track = if self.plays() { self.player.next_in(now) } else { u32::MAX };
        let letter = if self.is_on_a_key() { u32::MAX } else { self.draft.next_in(now) };
        let volume = if self.link.is_waiting() { u32::MAX } else { self.player.volume_due_in(now) };
        [clock, track, volume, letter].into_iter().fold(self.link.next_in(now), u32::min)
    }

    /// What to store, if something changed; [`App::saved`] must follow.
    pub fn to_save(&mut self) -> Option<[u8; store::LEN]> {
        core::mem::take(&mut self.save_due).then(|| self.store.write())
    }

    pub fn saved(&mut self, ok: bool) {
        self.dirty |= self.storage_failed == ok;
        self.storage_failed = !ok;
        if let Some(pairing) = &self.store.pairing
            && ok
            && self.link.status() == Status::Off
        {
            self.link.start(pairing.clone());
        }
    }

    pub fn draw(&mut self, s: &mut impl Surface, now: u32) {
        // what is pressed, if it is of the kind that this screen has
        macro_rules! pressed {
            ($kind:path) => {
                if let Some($kind(what)) = self.pressed { Some(what) } else { None }
            };
        }
        let (link, chats) = (&self.link, &self.chats);
        match self.screen {
            Screen::Launcher => {
                let clock = self.clock.filter(|_| self.own_time);
                launcher::draw(s, clock, link.status(), self.marked, pressed!(Target::Home));
            }
            Screen::Pairing => pairing::draw(s, &self.entry, pressed!(Target::Key)),
            Screen::Music(_) => {
                self.shown_second = self.player.position(now);
                music::draw(s, link, &self.player, self.cover.is_possible(), pressed!(Target::Music), now);
            }
            Screen::Cover(_) => music::draw_cover(s, link, &self.player, &mut self.cover),
            Screen::Volume(_) => music::draw_volume(s, link, &self.player, pressed!(Target::Volume)),
            Screen::Messages => chats::draw_list(s, link, chats, pressed!(Target::Chat)),
            Screen::Chat => chats::draw_chat(s, link, chats, pressed!(Target::Way)),
            Screen::Replies => chats::draw_replies(s, link, chats, pressed!(Target::Answer)),
            Screen::Write => {
                let question = (!self.chat_gone).then(|| chats.question());
                keyboard::draw(s, link.status(), chats.name(), question, &self.draft, pressed!(Target::Letter));
            }
            Screen::Map => {
                let confirm = self.confirm == Some(Target::EndTrip);
                map::draw(s, link, &self.map, self.clock, confirm, self.pressed == Some(Target::EndTrip));
            }
            Screen::Settings => {
                let phone = match (&self.store.pairing, self.confirm) {
                    (None, _) => Phone::Unpaired,
                    (Some(_), Some(Target::Setting(Item::Phone))) => Phone::Confirm,
                    (Some(_), _) => Phone::Paired,
                };
                settings::draw(s, self.store.settings, phone, self.storage_failed, pressed!(Target::Setting));
            }
        }
    }

    /// After [`App::take_progress`]: a whole screen every second would cost battery and could flicker.
    pub fn draw_progress(&mut self, s: &mut impl Surface, now: u32) {
        if matches!(self.screen, Screen::Cover(_)) {
            self.cover.draw_new(s);
            return;
        }
        self.shown_second = self.player.position(now);
        music::draw_progress(s, &self.player, now);
    }

    fn target_at(&self, x: i32, y: i32) -> Option<Target> {
        if self.screen != Screen::Launcher && is_header(y) {
            return Some(Target::Back);
        }
        match self.screen {
            Screen::Launcher => launcher::touch_at(x, y).map(Target::Home),
            Screen::Pairing => pairing::key_at(x, y).map(Target::Key),
            Screen::Music(_) if music::is_track(y) => self.cover.is_possible().then_some(Target::Track),
            Screen::Music(_) => music::button_at(&self.link, &self.player, x, y).map(Target::Music),
            Screen::Cover(_) => None,
            Screen::Volume(_) => music::step_at(x, y).map(Target::Volume),
            Screen::Messages => self.chats.chat_at(x, y).map(Target::Chat),
            Screen::Chat => self.chats.way_at(x, y).map(Target::Way),
            Screen::Replies => self.chats.reply_at(x, y).map(Target::Answer),
            Screen::Write => keyboard::key_at(&self.draft, x, y).map(Target::Letter),
            Screen::Map => (self.map.is_trip() && map::END.contains(x, y)).then_some(Target::EndTrip),
            Screen::Settings => settings::item_at(x, y).map(Target::Setting),
        }
    }

    fn press(&mut self, target: Option<Target>) {
        self.dirty |= self.pressed != target;
        self.pressed = target;
    }

    fn tap(&mut self, target: Target, now: u32) {
        let confirmed = self.confirm.take() == Some(target);
        match target {
            Target::Back => self.back(),
            Target::Home(Touch::Settings) => self.open(Screen::Settings),
            Target::Home(touch) => {
                if let Touch::Icon(screen) = touch {
                    self.marked = screen;
                }
                self.open(if self.store.pairing.is_none() { Screen::Pairing } else { self.marked });
            }
            Target::Key(key) => {
                if let Some(key) = self.entry.press(key) {
                    self.link.stop();
                    self.store.pairing = Some(Pairing { key, epoch: 1 });
                    self.save_due = true;
                    self.open(Screen::Launcher);
                }
            }
            Target::Music(button) => match self.player.action(button) {
                Some(action) => self.link.command(action),
                None => self.open(Screen::Volume(self.player.id())),
            },
            Target::Track => self.open(Screen::Cover(self.player.id())),
            Target::Volume(step) => self.change_volume(if step == music::Step::More { 1 } else { -1 }, now),
            Target::Chat(chat) => {
                self.chats.open(chat);
                if self.draft.chat != chat {
                    self.draft = Draft::new(chat);
                }
                self.open(Screen::Chat);
            }
            Target::Way(Way::Quick) => self.open(Screen::Replies),
            Target::Way(Way::Write) => self.open(Screen::Write),
            // without a session nothing would be sent, and nobody would say so
            Target::Answer(_) if self.link.status() != Status::Ready => {}
            Target::Answer(index) => {
                if let Some(reply) = self.chats.reply(index) {
                    self.link.command(reply);
                }
                self.open(Screen::Chat);
            }
            Target::Letter(keyboard::Key::Send) => self.send_draft(),
            Target::Letter(key) => self.draft.press(key, now),
            Target::EndTrip if confirmed => self.link.command(Action::EndTrip),
            Target::EndTrip => self.confirm = Some(target),
            Target::Setting(Item::Vibrate) => self.set(|s| s.vibrate = !s.vibrate),
            Target::Setting(Item::StayOn) => self.set(|s| s.stay_on = !s.stay_on),
            Target::Setting(Item::Phone) => match (self.store.pairing.is_some(), confirmed) {
                (false, _) => self.open(Screen::Pairing),
                (true, false) => self.confirm = Some(target),
                (true, true) => {
                    self.link.stop();
                    self.store.pairing = None;
                    self.player = Player::new(self.player.id());
                    self.chats = Chats::new();
                    self.draft = Draft::new(0);
                    self.save_due = true;
                }
            },
        }
        self.dirty = true;
    }

    fn send_draft(&mut self) {
        let text = Text::of(self.draft.text());
        if text.as_str().is_empty() || self.chat_gone || self.link.status() != Status::Ready {
            return;
        }
        self.link.command(Action::Reply { chat: self.draft.chat, text });
        self.open(Screen::Chat);
    }

    fn set(&mut self, change: impl FnOnce(&mut store::Settings)) {
        change(&mut self.store.settings);
        self.save_due = true;
    }

    fn open(&mut self, screen: Screen) {
        self.press(None); // a finger that is down was put on something of the last screen
        self.touched = None;
        if !matches!(self.screen, Screen::Music(_) | Screen::Volume(_) | Screen::Cover(_)) {
            self.player.outdate();
        }
        if self.screen == Screen::Launcher {
            self.chats.rewind();
        }
        if matches!(screen, Screen::Replies | Screen::Write) {
            self.chats.show_newest();
        }
        self.screen = screen;
        self.map = Map::new();
        self.entry = Entry::new(); // half a code must not wait on a watch that lies around
        self.confirm = None;
        self.chat_gone = false;
        self.dirty = true;
        self.link.show(match screen {
            Screen::Music(player) | Screen::Volume(player) | Screen::Cover(player) => {
                if self.player.id() != player {
                    self.player = Player::new(player);
                    self.cover.forget();
                }
                match screen {
                    Screen::Cover(_) => Topic::Cover { player, part: self.cover.wanted() },
                    _ => Topic::Music(player),
                }
            }
            Screen::Messages => self.chats.list_topic(),
            Screen::Chat | Screen::Replies | Screen::Write => self.chats.chat_topic(),
            Screen::Map => Topic::Map,
            Screen::Launcher | Screen::Pairing | Screen::Settings => Topic::None,
        });
    }

    pub fn status(&self) -> link::Status {
        self.link.status()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::tests::Phone as Peer;
    use cmflab_protocol::{
        AckResult, Action, ChatLine, Control, Directions, Navigation, PairingCode, PairingKey, Playback, PlayerState,
        Replies, Text,
    };

    const SPOTIFY: PlayerId = PlayerId::Spotify;
    const MUSIC: Screen = Screen::Music(SPOTIFY);
    const CODE: &str = "123456789012345678901235";

    fn key() -> PairingKey {
        PairingKey::from_code(&PairingCode::parse(CODE.as_bytes()).ok().unwrap())
    }

    fn started(stored: Option<&[u8]>) -> App {
        let mut app = App::new();
        app.start(stored);
        app
    }

    fn tap(app: &mut App, (x, y): (i32, i32)) {
        app.input(Input::Down(x, y), 0);
        app.input(Input::Up, 0);
    }

    fn save(app: &mut App) -> Vec<u8> {
        let bytes = app.to_save().expect("nothing to save");
        app.saved(true);
        bytes.to_vec()
    }

    fn send(app: &mut App) -> Option<Frame> {
        let frame = app.next_frame(0)?;
        app.sent(Sent::Queued, 0);
        Some(frame)
    }

    /// Paired by typing the code, saved.
    fn paired() -> App {
        let mut app = started(Some(&[]));
        tap(&mut app, launcher::centre_of(MUSIC));
        assert_eq!(app.screen(), Screen::Pairing);
        for digit in CODE.bytes() {
            tap(&mut app, pairing::centre_of(Key::Digit(digit - b'0')));
        }
        assert_eq!(app.screen(), Screen::Launcher);
        app
    }

    fn playing() -> (App, Peer) {
        let mut app = paired();
        save(&mut app);
        let (welcome, mut phone) = Peer::welcome(&key(), &send(&mut app).unwrap());
        app.receive(welcome.as_bytes(), 0);
        tap(&mut app, launcher::centre_of(MUSIC));
        assert_eq!(
            Message::decode(phone.hear(send(&mut app)).as_bytes()),
            Ok(Message::Sync(Topic::Music(PlayerId::Spotify)))
        );
        let state = PlayerState {
            playback: Playback::Playing,
            title: "Title",
            artist: "Artist",
            volume: Some(40),
            speed: 10,
            position: 84,
            duration: 210,
            ..PlayerState::none(SPOTIFY)
        };
        app.receive(phone.say(Message::Player(state)).as_bytes(), 0);
        assert!(app.take_tap());
        (app, phone)
    }

    #[test]
    fn nothing_is_sent_before_the_epoch_is_stored() {
        let mut app = paired();
        assert!(app.next_frame(0).is_none());
        app.to_save().unwrap();
        app.saved(false);
        assert!(app.next_frame(0).is_none(), "an epoch that may come back must not be used");
        app.saved(true);
        assert!(app.next_frame(0).is_some());
    }

    #[test]
    fn every_start_has_a_new_epoch() {
        let mut blob = save(&mut paired());
        let mut last = cmflab_protocol::HelloId { epoch: 1, number: 0 };
        for _ in 0..3 {
            let mut app = started(Some(&blob));
            blob = save(&mut app);
            let hello = send(&mut app).unwrap();
            let id = cmflab_protocol::read_hello(&key(), hello.as_bytes()).unwrap();
            assert!(id > last);
            last = id;
        }
    }

    #[test]
    fn a_music_button_sends_what_it_shows() {
        let (mut app, mut phone) = playing();
        tap(&mut app, music::centre_of(music::Button::PlayPause));
        let sent = phone.hear(send(&mut app));
        assert_eq!(
            Message::decode(sent.as_bytes()),
            Ok(Message::Command { id: 1, action: Action::Music(PlayerId::Spotify, Control::Pause) })
        );
        assert!(app.take_tap());
        assert!(!app.take_tap());
    }

    /// The list with two chats, and the first one open with its text and replies.
    fn chatting() -> (App, Peer) {
        let (mut app, mut phone) = playing();
        app.input(Input::Back, 0);
        tap(&mut app, launcher::centre_of(Screen::Messages));
        assert_eq!(
            Message::decode(phone.hear(send(&mut app)).as_bytes()),
            Ok(Message::Sync(Topic::Messages { page: 0 }))
        );
        for (index, chat) in [(0, 40), (1, 41)] {
            let line = ChatLine { index, count: 2, chat, name: "Zoë", preview: "Ci sei?" };
            app.receive(phone.say(Message::Chat(line)).as_bytes(), 0);
        }
        tap(&mut app, chats::tests::row_centre(0));
        assert_eq!(
            Message::decode(phone.hear(send(&mut app)).as_bytes()),
            Ok(Message::Sync(Topic::Chat { chat: 40, page: 0 }))
        );
        app.receive(
            phone.say(Message::ChatText { chat: 40, page: 0, pages: 1, part: 0, parts: 1, text: "Ci sei?" }).as_bytes(),
            0,
        );
        app.receive(phone.say(Message::Replies(Replies::new(&["Sì", "No"]))).as_bytes(), 0);
        (app, phone)
    }

    #[test]
    fn a_reply_goes_to_the_open_chat_with_the_text_on_the_screen() {
        let (mut app, mut phone) = chatting();
        tap(&mut app, chats::tests::way_centre(Way::Quick));
        assert_eq!(app.screen(), Screen::Replies);
        assert!(app.next_frame(0).is_none(), "still the same chat");
        tap(&mut app, chats::tests::row_centre(1));
        assert_eq!(app.screen(), Screen::Chat);
        let action = Action::Reply { chat: 40, text: Text::of("No") };
        assert_eq!(Message::decode(phone.hear(send(&mut app)).as_bytes()), Ok(Message::Command { id: 1, action }));
        assert!(app.next_frame(0).is_none(), "once");
    }

    const fn letter(index: usize) -> keyboard::Key {
        keyboard::Key::Character(index)
    }

    /// Taps keys of the keypad at `now`.
    fn write(app: &mut App, keys: &[keyboard::Key], now: u32) {
        for &key in keys {
            let (x, y) = keyboard::centre_of(key);
            app.input(Input::Down(x, y), now);
            app.input(Input::Up, now);
        }
    }

    /// "Ok" is written, not sent.
    fn writing() -> (App, Peer) {
        let (mut app, phone) = chatting();
        tap(&mut app, chats::tests::way_centre(Way::Write));
        assert_eq!(app.screen(), Screen::Write);
        assert!(app.next_frame(0).is_none(), "still the same chat");
        write(&mut app, &[letter(4), letter(4), letter(4), letter(3), letter(3)], 0);
        assert_eq!(app.draft.text(), "Ok");
        (app, phone)
    }

    fn reply_command(phone: &mut Peer, app: &mut App) -> u16 {
        let action = Action::Reply { chat: 40, text: Text::of("Ok") };
        match Message::decode(phone.hear(send(app)).as_bytes()) {
            Ok(Message::Command { id, action: sent }) if sent == action => id,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_typed_reply_is_sent_once_and_kept_until_the_messenger_has_it() {
        let (mut app, mut phone) = writing();
        write(&mut app, &[keyboard::Key::Send], 0);
        assert_eq!(app.screen(), Screen::Chat);
        let id = reply_command(&mut phone, &mut app);
        assert!(app.next_frame(0).is_none(), "once");
        assert_eq!(app.draft.text(), "Ok");
        app.receive(phone.say(Message::Ack { id, result: AckResult::Done }).as_bytes(), 0);
        assert_eq!(app.draft.text(), "");
    }

    #[test]
    fn a_reply_that_failed_can_be_sent_again_without_typing() {
        let (mut app, mut phone) = writing();
        write(&mut app, &[keyboard::Key::Send], 0);
        let id = reply_command(&mut phone, &mut app);
        app.receive(phone.say(Message::Ack { id, result: AckResult::Failed }).as_bytes(), 0);
        tap(&mut app, chats::tests::way_centre(Way::Write));
        assert_eq!(app.draft.text(), "Ok");
        write(&mut app, &[keyboard::Key::Send], 0);
        assert!(reply_command(&mut phone, &mut app) > id);
    }

    #[test]
    fn nothing_empty_is_sent() {
        let (mut app, _) = chatting();
        tap(&mut app, chats::tests::way_centre(Way::Write));
        write(&mut app, &[keyboard::Key::Space, keyboard::Key::Send], 0);
        assert_eq!(app.screen(), Screen::Write);
        assert!(app.next_frame(0).is_none());
    }

    #[test]
    fn a_draft_waits_for_its_chat_and_does_not_reach_another() {
        let (mut app, _) = writing();
        app.input(Input::Back, 0);
        assert_eq!(app.screen(), Screen::Chat);
        app.input(Input::Back, 0);
        tap(&mut app, chats::tests::row_centre(0));
        assert_eq!(app.draft.text(), "Ok");
        app.input(Input::Back, 0);
        tap(&mut app, chats::tests::row_centre(1));
        assert_eq!((app.draft.chat, app.draft.text()), (41, ""));
    }

    #[test]
    fn a_chat_that_goes_while_the_user_writes_is_said_there() {
        let (mut app, mut phone) = writing();
        app.receive(phone.say(Message::ChatGone { chat: 40 }).as_bytes(), 0);
        assert_eq!((app.screen(), app.draft.text()), (Screen::Write, "Ok"));
        write(&mut app, &[keyboard::Key::Send], 0);
        assert!(app.next_frame(0).is_none());
        app.input(Input::Back, 0);
        assert_eq!(app.screen(), Screen::Messages);
    }

    #[test]
    fn the_app_wakes_up_when_a_letter_is_final() {
        let (mut app, _) = writing();
        app.take_dirty();
        let wait = app.sleep(0);
        assert!(wait > 0 && wait < 2000);
        assert!(app.next_frame(wait).is_none());
        assert!(app.take_dirty());
    }

    #[test]
    fn a_chat_that_is_gone_closes() {
        let (mut app, mut phone) = chatting();
        tap(&mut app, chats::tests::way_centre(Way::Quick));
        app.receive(phone.say(Message::ChatGone { chat: 40 }).as_bytes(), 0);
        assert_eq!(app.screen(), Screen::Messages);
    }

    #[test]
    fn a_reply_from_an_old_page_answers_the_newest_message() {
        let (mut app, mut phone) = chatting();
        let page = |page, text| Message::ChatText { chat: 40, page, pages: 2, part: 0, parts: 1, text };
        app.receive(phone.say(page(0, "Ci sei?")).as_bytes(), 0);
        app.input(Input::Turn(-1), 0);
        let asked = phone.hear(send(&mut app));
        assert_eq!(Message::decode(asked.as_bytes()), Ok(Message::Sync(Topic::Chat { chat: 40, page: 1 })));
        app.receive(phone.say(page(1, "Ieri")).as_bytes(), 0);
        tap(&mut app, chats::tests::way_centre(Way::Write));
        assert_eq!((app.screen(), app.chats.question()), (Screen::Write, ""));
        let asked = phone.hear(send(&mut app));
        assert_eq!(Message::decode(asked.as_bytes()), Ok(Message::Sync(Topic::Chat { chat: 40, page: 0 })));
        app.receive(phone.say(page(0, "Ci sei?")).as_bytes(), 0);
        assert_eq!(app.chats.question(), "Ci sei?");
    }

    #[test]
    fn a_list_that_moves_under_the_finger_does_not_open_another_chat() {
        let (mut app, mut phone) = chatting();
        app.input(Input::Back, 0);
        let (x, y) = chats::tests::row_centre(0);
        app.input(Input::Down(x, y), 0);
        let line = ChatLine { index: 0, count: 1, chat: 77, name: "Ugo", preview: "Nuovo" };
        app.receive(phone.say(Message::Chat(line)).as_bytes(), 0);
        app.input(Input::Up, 0);
        assert_eq!(
            app.chats.chat_topic(),
            Topic::Chat { chat: 40, page: 0 },
            "the one that was there when the finger came down"
        );
    }

    #[test]
    fn an_old_map_is_not_shown_again() {
        let (mut app, mut phone) = playing();
        app.input(Input::Back, 0);
        tap(&mut app, launcher::centre_of(Screen::Map));
        assert_eq!(Message::decode(phone.hear(send(&mut app)).as_bytes()), Ok(Message::Sync(Topic::Map)));
        let mut arrive = |app: &mut App| {
            let directions = Directions { state: Navigation::Underway, street: "Via Roma", ..Directions::default() };
            app.receive(phone.say(Message::Directions(directions)).as_bytes(), 0);
            assert!(app.map.is_known() && app.take_dirty());
        };
        arrive(&mut app);
        app.input(Input::Hidden, 0);
        app.input(Input::Shown, 300_000);
        assert!(!app.map.is_known(), "the user has walked on for five minutes");
        arrive(&mut app);
        app.input(Input::Back, 0);
        tap(&mut app, launcher::centre_of(Screen::Map));
        assert!(!app.map.is_known());
    }

    #[test]
    fn ending_a_trip_takes_two_taps() {
        let (mut app, mut phone) = playing();
        app.input(Input::Back, 0);
        tap(&mut app, launcher::centre_of(Screen::Map));
        phone.hear(send(&mut app));
        let end = (map::END.x, map::END.y);
        tap(&mut app, end);
        assert!(app.confirm.is_none(), "there is no trip yet");
        let directions = |state| Message::Directions(Directions { state, street: "Via Roma", ..Directions::default() });
        app.receive(phone.say(directions(Navigation::Underway)).as_bytes(), 0);
        tap(&mut app, end);
        assert!(app.next_frame(0).is_none());
        app.receive(phone.say(directions(Navigation::Underway)).as_bytes(), 0);
        tap(&mut app, end);
        assert_eq!(
            Message::decode(phone.hear(send(&mut app)).as_bytes()),
            Ok(Message::Command { id: 1, action: Action::EndTrip })
        );
        tap(&mut app, end);
        app.receive(phone.say(directions(Navigation::Idle)).as_bytes(), 0);
        app.receive(phone.say(directions(Navigation::Underway)).as_bytes(), 0);
        tap(&mut app, end);
        assert!(app.next_frame(0).is_none(), "another trip needs its own two taps");
    }

    #[test]
    fn the_crown_marks_what_the_button_opens() {
        let (mut app, mut phone) = playing();
        app.input(Input::Back, 0);
        assert_eq!(app.marked, MUSIC, "what was open last");
        app.take_dirty();
        app.input(Input::Turn(1), 0);
        assert!(app.take_dirty());
        tap(&mut app, launcher::OPEN_CENTRE);
        assert_eq!(app.screen(), Screen::Music(PlayerId::Metrolist));
        assert_eq!(
            Message::decode(phone.hear(send(&mut app)).as_bytes()),
            Ok(Message::Sync(Topic::Music(PlayerId::Metrolist)))
        );
        assert!(!app.player.has_track(), "the other player's track is not shown here");
    }

    #[test]
    fn the_crown_changes_the_volume_with_one_command() {
        let (mut app, mut phone) = playing();
        for now in [0, 20, 40] {
            app.input(Input::Turn(1), now);
        }
        assert_eq!(app.screen(), Screen::Volume(SPOTIFY));
        assert!(app.next_frame(40).is_none(), "the crown may go on");
        let wait = app.sleep(40);
        let sent = phone.hear(app.next_frame(40 + wait));
        app.sent(Sent::Queued, 40 + wait);
        assert_eq!(
            Message::decode(sent.as_bytes()),
            Ok(Message::Command { id: 1, action: Action::Volume(SPOTIFY, 55) })
        );
        assert!(app.next_frame(1000).is_none());
        app.input(Input::Back, 1000);
        assert_eq!(app.screen(), MUSIC);
    }

    /// What the phone gets when the crown rests.
    fn turned(app: &mut App, phone: &mut Peer, now: u32) -> Option<Action> {
        let frame = app.next_frame(now)?;
        app.sent(Sent::Queued, now);
        match Message::decode(phone.hear(Some(frame)).as_bytes()) {
            Ok(Message::Command { action, .. }) => Some(action),
            _ => None,
        }
    }

    fn at_volume(level: u8) -> Message<'static> {
        Message::Player(PlayerState { playback: Playback::Playing, volume: Some(level), ..PlayerState::none(SPOTIFY) })
    }

    #[test]
    fn one_volume_at_a_time() {
        let (mut app, mut phone) = playing();
        app.input(Input::Turn(1), 0);
        assert_eq!(turned(&mut app, &mut phone, 500), Some(Action::Volume(SPOTIFY, 45)));
        app.input(Input::Turn(1), 510);
        assert!(app.next_frame(1010).is_none(), "the phone has not answered");
        assert!(app.sleep(1010) > 1000, "and nothing is left to do until then");
        app.receive(phone.say(Message::Ack { id: 1, result: AckResult::Done }).as_bytes(), 1020);
        app.receive(phone.say(at_volume(43)).as_bytes(), 1030);
        assert_eq!(turned(&mut app, &mut phone, 1030), Some(Action::Volume(SPOTIFY, 48)));
    }

    #[test]
    fn a_volume_does_not_wait_behind_a_popup() {
        let (mut app, mut phone) = playing();
        app.input(Input::Turn(1), 0);
        app.input(Input::Hidden, 100);
        app.input(Input::Shown, 600_000);
        assert_eq!(turned(&mut app, &mut phone, 600_000), None);
        app.receive(phone.say(at_volume(20)).as_bytes(), 600_000);
        assert_eq!((app.next_frame(600_500).is_none(), app.player.level()), (true, Some(20)));
    }

    #[test]
    fn a_finger_on_a_button_means_nothing_on_the_next_screen() {
        let (mut app, _) = playing();
        let (x, y) = music::centre_of(music::Button::Next);
        app.input(Input::Down(x, y), 0);
        app.input(Input::Turn(1), 0);
        app.input(Input::Up, 0);
        assert_eq!((app.screen(), app.next_frame(0).is_none()), (Screen::Volume(SPOTIFY), true));
    }

    #[test]
    fn hiding_the_app_forgets_the_first_of_two_taps() {
        let (mut app, mut phone) = playing();
        app.input(Input::Back, 0);
        tap(&mut app, launcher::centre_of(Screen::Map));
        phone.hear(send(&mut app));
        let trip = Directions { state: Navigation::Underway, street: "Via Roma", ..Directions::default() };
        app.receive(phone.say(Message::Directions(trip)).as_bytes(), 0);
        tap(&mut app, (map::END.x, map::END.y));
        assert!(app.confirm.is_some());
        app.input(Input::Hidden, 0);
        assert!(app.confirm.is_none());
    }

    #[test]
    fn the_volume_has_buttons_for_those_who_do_not_find_the_crown() {
        let (mut app, _) = playing();
        tap(&mut app, music::centre_of(music::Button::Volume));
        assert_eq!(app.screen(), Screen::Volume(SPOTIFY));
        for step in [music::Step::Less, music::Step::Less, music::Step::More] {
            tap(&mut app, music::step_centre(step));
        }
        assert_eq!(app.player.level(), Some(35));
    }

    #[test]
    fn a_player_without_volume_has_no_way_to_it() {
        let (mut app, mut phone) = playing();
        let state = PlayerState { playback: Playback::Playing, ..PlayerState::none(SPOTIFY) };
        app.receive(phone.say(Message::Player(state)).as_bytes(), 0);
        tap(&mut app, music::centre_of(music::Button::Volume));
        app.input(Input::Turn(1), 0);
        assert_eq!(app.screen(), MUSIC);
    }

    #[test]
    fn only_the_position_is_drawn_every_second() {
        let (mut app, _) = playing();
        let mut screen = cmf_wp2_ui::Count::default();
        assert!(app.take_dirty());
        app.draw(&mut screen, 0);
        assert!(!app.take_dirty() && !app.take_progress(999));
        assert_eq!(app.sleep(0), 1000);
        assert!(app.take_progress(1000));
        app.draw_progress(&mut screen, 1000);
        assert!(!app.take_progress(1000));
        app.input(Input::Hidden, 0);
        assert!(!app.take_progress(9000));
    }

    #[test]
    fn the_first_screen_follows_the_clock() {
        let clock = |minute, second| Some(Clock { hour: 9, minute, second });
        let mut app = started(Some(&[]));
        app.take_dirty();
        app.set_clock(clock(40, 0));
        assert!(!app.take_dirty(), "the loader shows it");
        app.set_own_time(true);
        app.set_clock(clock(41, 0));
        assert!(app.take_dirty());
        app.set_clock(clock(41, 50));
        assert!(!app.take_dirty());
        assert_eq!(app.sleep(0), 10_000);
        app.set_clock(clock(42, 0));
        assert!(app.take_dirty());
        app.open(Screen::Settings);
        app.take_dirty();
        app.set_clock(clock(43, 0));
        assert!(!app.take_dirty(), "no time is shown there");
        assert_eq!(app.sleep(0), u32::MAX);
    }

    #[test]
    fn a_time_of_arrival_can_be_tomorrow() {
        let mut text = Label::new();
        Clock { hour: 23, minute: 50, second: 0 }.after(75).write(&mut text);
        assert_eq!(text.as_str(), "01:05");
    }

    #[test]
    fn the_header_leads_back() {
        let (mut app, _) = playing();
        tap(&mut app, (233, 40));
        assert_eq!(app.screen(), Screen::Launcher);
        tap(&mut app, (233, 40));
        assert!(!app.is_over(), "the first screen has no header");
    }

    #[test]
    fn moving_away_or_swiping_back_is_not_a_tap() {
        let (mut app, _) = playing();
        let (x, y) = music::centre_of(music::Button::Next);
        app.input(Input::Down(x, y), 0);
        app.input(Input::Move(x + 1, y), 0);
        app.input(Input::Move(233, 80), 0);
        app.input(Input::Move(x, y), 0);
        app.input(Input::Up, 0);
        assert!(app.next_frame(0).is_none());

        app.input(Input::Down(x, y), 0);
        app.input(Input::Back, 0);
        app.input(Input::Up, 0);
        assert_eq!(app.screen(), Screen::Launcher);
        assert!(!app.take_tap());
    }

    #[test]
    fn a_hidden_app_is_silent_and_asks_again_when_it_returns() {
        let (mut app, mut phone) = playing();
        app.input(Input::Hidden, 0);
        assert!(app.next_frame(1_000_000).is_none());
        assert!(!app.take_dirty());
        assert_eq!(app.sleep(0), u32::MAX);
        app.input(Input::Shown, 1_000_000);
        assert!(app.take_dirty());
        let sync = phone.hear(app.next_frame(1_000_000));
        assert_eq!(Message::decode(sync.as_bytes()), Ok(Message::Sync(Topic::Music(PlayerId::Spotify))));
    }

    #[test]
    fn back_leads_to_the_launcher_and_then_out() {
        let mut app = started(Some(&[]));
        tap(&mut app, launcher::centre_of(Screen::Settings));
        tap(&mut app, settings::centre_of(Item::Phone));
        assert_eq!(app.screen(), Screen::Pairing);
        for screen in [Screen::Settings, Screen::Launcher] {
            app.input(Input::Back, 0);
            assert_eq!(app.screen(), screen);
        }
        assert!(!app.is_over());
        app.input(Input::Back, 0);
        assert!(app.is_over());
    }

    #[test]
    fn leaving_the_pairing_screen_forgets_the_digits() {
        let mut app = started(Some(&[]));
        app.open(Screen::Pairing);
        tap(&mut app, pairing::centre_of(Key::Digit(1)));
        app.input(Input::Back, 0);
        tap(&mut app, settings::centre_of(Item::Phone));
        for digit in CODE.bytes() {
            tap(&mut app, pairing::centre_of(Key::Digit(digit - b'0')));
        }
        assert!(app.store.pairing.is_some());
    }

    #[test]
    fn forgetting_the_phone_takes_two_taps() {
        let (mut app, _) = playing();
        app.open(Screen::Settings);
        tap(&mut app, settings::centre_of(Item::Phone));
        assert!(app.store.pairing.is_some());
        tap(&mut app, settings::centre_of(Item::Vibrate));
        tap(&mut app, settings::centre_of(Item::Phone));
        assert!(app.store.pairing.is_some(), "another tap in between cancels");
        tap(&mut app, settings::centre_of(Item::Phone));
        assert!(app.store.pairing.is_none());
        assert_eq!(app.status(), Status::Off);
        assert!(Store::read(&save(&mut app)).pairing.is_none());
        assert!(app.next_frame(0).is_none());
    }

    #[test]
    fn settings_are_kept_and_do_not_disturb_the_session() {
        let (mut app, _) = playing();
        app.open(Screen::Settings);
        tap(&mut app, settings::centre_of(Item::StayOn));
        let blob = save(&mut app);
        assert_eq!(app.status(), Status::Ready);
        assert!(started(Some(&blob)).stay_on());
    }

    #[test]
    fn garbage_changes_nothing() {
        let (mut app, _) = playing();
        app.take_dirty();
        for bytes in [&b""[..], b"R1Q something else", &[0xFF; 128]] {
            app.receive(bytes, 0);
        }
        assert!(!app.take_dirty());
    }
}
