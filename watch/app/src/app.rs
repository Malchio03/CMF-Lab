//! The whole app without the watch: which screen is shown, what a touch does, what has to be sent or saved.

use crate::chats::{self, Change, Chats};
use crate::link::{Link, Sent, Status};
use crate::map::{self, Map};
use crate::music::{self, Player};
use crate::pairing::{self, Entry, Key};
use crate::settings::{self, Item, Phone};
use crate::store::{self, Pairing, Store};
use crate::{launcher, link};
use cmf_wp2_ui::Surface;
use cmflab_protocol::{Frame, Message, PlayerId, Topic};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Launcher,
    Pairing,
    Music,
    /// The list of chats.
    Messages,
    Chat,
    /// The replies to choose from.
    Replies,
    Map,
    Settings,
}

/// Something that can be tapped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Open(Screen),
    Key(Key),
    Music(music::Button),
    /// By its number: the list can move under the finger.
    Chat(u16),
    Reply,
    Answer(usize),
    Setting(Item),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// The finger touched the screen, or moved on it.
    Down(i32, i32),
    Move(i32, i32),
    /// The finger left. The SDK warns that the position in this event is not reliable, so it has none here.
    Up,
    /// The crown was pressed, or the user swiped right.
    Back,
    Hidden,
    Shown,
}

pub struct App {
    screen: Screen,
    store: Store,
    link: Link,
    player: Player,
    chats: Chats,
    map: Map,
    entry: Entry,
    pressed: Option<Target>,
    confirm_forget: bool,
    visible: bool,
    save_due: bool,
    storage_failed: bool,
    dirty: bool,
    tapped: bool,
    over: bool,
}

impl App {
    /// `stored` is what [`App::to_save`] gave in an earlier run; `None` if it could not be read.
    pub fn new(stored: Option<&[u8]>) -> Self {
        let mut store = stored.map(Store::read).unwrap_or_default();
        // Every start has its own epoch. The link starts when the new one is safely stored: see `saved`.
        if let Some(pairing) = store.pairing.take() {
            store.pairing = pairing.epoch.checked_add(1).map(|epoch| Pairing { epoch, ..pairing });
        }
        App {
            screen: Screen::Launcher,
            save_due: store.pairing.is_some(),
            store,
            link: Link::new(),
            player: Player::new(),
            chats: Chats::new(),
            map: Map::new(),
            entry: Entry::new(),
            pressed: None,
            confirm_forget: false,
            visible: true,
            storage_failed: stored.is_none(),
            dirty: true,
            tapped: false,
            over: false,
        }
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

    /// Whether to redraw; asking clears the flag. A hidden app never draws.
    pub fn take_dirty(&mut self) -> bool {
        let changed = self.link.take_changed();
        self.dirty |= changed;
        self.visible && core::mem::take(&mut self.dirty)
    }

    /// Whether to give the user a tick for a tap; asking clears the flag.
    pub fn take_tap(&mut self) -> bool {
        core::mem::take(&mut self.tapped) && self.store.settings.vibrate
    }

    pub fn input(&mut self, input: Input, now: u32) {
        match input {
            Input::Down(x, y) => self.press(self.target_at(x, y)),
            // leaving what was touched cancels it for good, also when the finger comes back
            Input::Move(x, y) if self.pressed != self.target_at(x, y) => self.press(None),
            Input::Move(..) => {}
            Input::Up => {
                if let Some(target) = self.pressed {
                    self.press(None);
                    self.tapped = true;
                    self.tap(target);
                }
            }
            Input::Back => {
                self.press(None); // a swipe that began on a button is not a tap
                match self.screen {
                    Screen::Launcher => self.over = true,
                    Screen::Pairing => self.open(Screen::Settings),
                    Screen::Chat => self.open(Screen::Messages),
                    Screen::Replies => self.open(Screen::Chat),
                    Screen::Music | Screen::Messages | Screen::Map | Screen::Settings => self.open(Screen::Launcher),
                }
            }
            Input::Hidden => {
                self.press(None);
                self.visible = false;
            }
            Input::Shown => {
                self.visible = true;
                self.dirty = true;
                self.map = Map::new(); // the user has walked on since
                self.link.resumed(now);
            }
        }
    }

    /// The next frame to send; [`App::sent`] must follow. A hidden app sends nothing.
    pub fn next_frame(&mut self, now: u32) -> Option<Frame> {
        if self.visible { self.link.next_frame(now) } else { None }
    }

    pub fn sent(&mut self, sent: Sent, now: u32) {
        self.link.sent(sent, now);
    }

    pub fn receive(&mut self, bytes: &[u8], now: u32) {
        let Some(plain) = self.link.receive(bytes, now) else { return };
        match Message::decode(plain.as_bytes()) {
            Ok(Message::Player(state)) => self.player.set(state),
            Ok(message @ (Message::Directions(_) | Message::Map { .. })) => {
                if !self.map.take(&message) {
                    return;
                }
            }
            Ok(message) => match self.chats.take(&message) {
                Change::Nothing => return,
                Change::Content => {
                    // a finger that is down was put on something else
                    if matches!(message, Message::Replies(_)) && self.screen == Screen::Replies {
                        self.press(None);
                    }
                }
                Change::Gone if matches!(self.screen, Screen::Chat | Screen::Replies) => self.open(Screen::Messages),
                Change::Gone => {}
            },
            Err(_) => return,
        }
        self.dirty = true;
    }

    /// Milliseconds the app can sleep if nothing happens.
    pub fn sleep(&self, now: u32) -> u32 {
        if self.visible { self.link.next_in(now) } else { u32::MAX }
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

    pub fn draw(&self, s: &mut impl Surface) {
        match self.screen {
            Screen::Launcher => {
                let pressed = if let Some(Target::Open(screen)) = self.pressed { Some(screen) } else { None };
                launcher::draw(s, self.link.status(), pressed);
            }
            Screen::Pairing => {
                let pressed = if let Some(Target::Key(key)) = self.pressed { Some(key) } else { None };
                pairing::draw(s, &self.entry, pressed);
            }
            Screen::Music => {
                let pressed = if let Some(Target::Music(button)) = self.pressed { Some(button) } else { None };
                music::draw(s, &self.link, &self.player, pressed);
            }
            Screen::Messages => {
                let pressed = if let Some(Target::Chat(chat)) = self.pressed { Some(chat) } else { None };
                chats::draw_list(s, &self.link, &self.chats, pressed);
            }
            Screen::Chat => chats::draw_chat(s, &self.link, &self.chats, self.pressed == Some(Target::Reply)),
            Screen::Replies => {
                let pressed = if let Some(Target::Answer(index)) = self.pressed { Some(index) } else { None };
                chats::draw_replies(s, &self.link, &self.chats, pressed);
            }
            Screen::Map => map::draw(s, &self.link, &self.map),
            Screen::Settings => {
                let pressed = if let Some(Target::Setting(item)) = self.pressed { Some(item) } else { None };
                let phone = match (&self.store.pairing, self.confirm_forget) {
                    (None, _) => Phone::Unpaired,
                    (Some(_), false) => Phone::Paired,
                    (Some(_), true) => Phone::Confirm,
                };
                settings::draw(s, self.store.settings, phone, self.storage_failed, pressed);
            }
        }
    }

    fn target_at(&self, x: i32, y: i32) -> Option<Target> {
        match self.screen {
            Screen::Launcher => launcher::entry_at(x, y).map(Target::Open),
            Screen::Pairing => pairing::key_at(x, y).map(Target::Key),
            Screen::Music => music::button_at(x, y).map(Target::Music),
            Screen::Messages => self.chats.chat_at(x, y).map(Target::Chat),
            Screen::Chat => (self.chats.can_reply() && chats::REPLY.contains(x, y)).then_some(Target::Reply),
            Screen::Replies => self.chats.reply_at(x, y).map(Target::Answer),
            Screen::Map => None,
            Screen::Settings => settings::item_at(x, y).map(Target::Setting),
        }
    }

    fn press(&mut self, target: Option<Target>) {
        self.dirty |= self.pressed != target;
        self.pressed = target;
    }

    fn tap(&mut self, target: Target) {
        let confirmed = core::mem::take(&mut self.confirm_forget);
        match target {
            Target::Open(Screen::Music | Screen::Messages | Screen::Map) if self.store.pairing.is_none() => {
                self.open(Screen::Pairing);
            }
            Target::Open(screen) => self.open(screen),
            Target::Key(key) => {
                if let Some(key) = self.entry.press(key) {
                    self.link.stop();
                    self.store.pairing = Some(Pairing { key, epoch: 1 });
                    self.save_due = true;
                    self.open(Screen::Launcher);
                }
            }
            Target::Music(button) => self.link.command(self.player.action(button)),
            Target::Chat(chat) => {
                self.chats.open(chat);
                self.open(Screen::Chat);
            }
            Target::Reply => self.open(Screen::Replies),
            Target::Answer(index) => {
                if let Some(reply) = self.chats.reply(index) {
                    self.link.command(reply);
                }
                self.open(Screen::Chat);
            }
            Target::Setting(Item::Vibrate) => self.set(|s| s.vibrate = !s.vibrate),
            Target::Setting(Item::StayOn) => self.set(|s| s.stay_on = !s.stay_on),
            Target::Setting(Item::Phone) => match (self.store.pairing.is_some(), confirmed) {
                (false, _) => self.open(Screen::Pairing),
                (true, false) => self.confirm_forget = true,
                (true, true) => {
                    self.link.stop();
                    self.store.pairing = None;
                    self.player = Player::new();
                    self.chats = Chats::new();
                    self.save_due = true;
                }
            },
        }
        self.dirty = true;
    }

    fn set(&mut self, change: impl FnOnce(&mut store::Settings)) {
        change(&mut self.store.settings);
        self.save_due = true;
    }

    fn open(&mut self, screen: Screen) {
        self.screen = screen;
        self.map = Map::new();
        self.entry = Entry::new(); // half a code must not wait on a watch that lies around
        self.confirm_forget = false;
        self.dirty = true;
        self.link.show(match screen {
            Screen::Music => Topic::Music(PlayerId::Spotify),
            Screen::Messages => Topic::Messages,
            Screen::Chat | Screen::Replies => Topic::Chat(self.chats.current()),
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
        Action, ChatLine, Control, Directions, Navigation, PairingCode, PairingKey, Playback, PlayerState, Replies,
        Text,
    };

    const CODE: &str = "123456789012345678901235";

    fn key() -> PairingKey {
        PairingKey::from_code(&PairingCode::parse(CODE.as_bytes()).ok().unwrap())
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
        let mut app = App::new(Some(&[]));
        tap(&mut app, launcher::centre_of(Screen::Music));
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
        tap(&mut app, launcher::centre_of(Screen::Music));
        assert_eq!(
            Message::decode(phone.hear(send(&mut app)).as_bytes()),
            Ok(Message::Sync(Topic::Music(PlayerId::Spotify)))
        );
        let state = PlayerState {
            playback: Playback::Playing,
            title: "Title",
            artist: "Artist",
            ..PlayerState::none(PlayerId::Spotify)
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
            let mut app = App::new(Some(&blob));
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
        assert_eq!(Message::decode(phone.hear(send(&mut app)).as_bytes()), Ok(Message::Sync(Topic::Messages)));
        for (index, chat) in [(0, 40), (1, 41)] {
            let line = ChatLine { index, count: 2, chat, name: "Zoë", preview: "Ci sei?" };
            app.receive(phone.say(Message::Chat(line)).as_bytes(), 0);
        }
        tap(&mut app, chats::tests::row_centre(0));
        assert_eq!(Message::decode(phone.hear(send(&mut app)).as_bytes()), Ok(Message::Sync(Topic::Chat(40))));
        app.receive(phone.say(Message::ChatText { chat: 40, part: 0, parts: 1, text: "Ci sei?" }).as_bytes(), 0);
        app.receive(phone.say(Message::Replies(Replies::new(&["Sì", "No"]))).as_bytes(), 0);
        (app, phone)
    }

    #[test]
    fn a_reply_goes_to_the_open_chat_with_the_text_on_the_screen() {
        let (mut app, mut phone) = chatting();
        tap(&mut app, (cmf_wp2_ui::C, chats::REPLY.y));
        assert_eq!(app.screen(), Screen::Replies);
        assert!(app.next_frame(0).is_none(), "still the same chat");
        tap(&mut app, chats::tests::row_centre(1));
        assert_eq!(app.screen(), Screen::Chat);
        let action = Action::Reply { chat: 40, text: Text::of("No") };
        assert_eq!(Message::decode(phone.hear(send(&mut app)).as_bytes()), Ok(Message::Command { id: 1, action }));
        assert!(app.next_frame(0).is_none(), "once");
    }

    #[test]
    fn a_chat_that_is_gone_closes() {
        let (mut app, mut phone) = chatting();
        tap(&mut app, (cmf_wp2_ui::C, chats::REPLY.y));
        app.receive(phone.say(Message::ChatGone { chat: 40 }).as_bytes(), 0);
        assert_eq!(app.screen(), Screen::Messages);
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
        assert_eq!(app.chats.current(), 40, "the one that was there when the finger came down");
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
    fn moving_away_or_swiping_back_is_not_a_tap() {
        let (mut app, _) = playing();
        let (x, y) = music::centre_of(music::Button::Next);
        app.input(Input::Down(x, y), 0);
        app.input(Input::Move(x + 1, y), 0);
        app.input(Input::Move(233, 60), 0);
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
        let mut app = App::new(Some(&[]));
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
        let mut app = App::new(Some(&[]));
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
        assert!(App::new(Some(&blob)).stay_on());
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
