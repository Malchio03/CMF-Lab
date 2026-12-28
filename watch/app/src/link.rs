//! The connection to the phone: finds it, keeps the session alive, and knows what became of each command.
//!
//! It decides, and never sends: [`Link::next_frame`] gives the frame that is due, and [`Link::sent`] hears how the
//! SDK took it. Times are the watch's milliseconds, which start again after 49 days, hence the wrapping arithmetic.

use crate::store::Pairing;
use cmflab_protocol::{
    AckResult, Action, Channel, CommandTracker, Frame, Greeting, HelloId, Message, Outcome, Plain, Topic,
};

/// How often the watch asks for a session while it has none.
pub const HELLO_EVERY_MS: u32 = 3000;
/// Silence after which the watch checks that the phone is still there.
pub const PING_AFTER_MS: u32 = 10_000;
/// How long the phone has to answer before the session counts as lost.
pub const ANSWER_WITHIN_MS: u32 = 4000;
/// Pause before trying again when the SDK's outgoing queue is full.
pub const RETRY_MS: u32 = 250;
/// How long the outcome of a command stays on the screen.
pub const NOTICE_MS: u32 = 5000;

/// How `Api::send` answered. `Queued` does not mean the phone has it: only an ACK does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sent {
    Queued,
    QueueFull,
    NoPhone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// No phone is paired, or the storage does not work.
    Off,
    /// The last send failed: no phone app is listening.
    NoPhone,
    /// HELLO is on its way, WELCOME has not come yet.
    Searching,
    Ready,
}

/// What to tell the user about their last command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    Requested,
    /// Never left the watch.
    Busy,
    Unknown,
    Refused(AckResult),
    /// The phone did it. Only told for replies: music shows the result by itself.
    Done,
}

enum State {
    Off,
    Searching { greeting: Option<Greeting>, greeted_at: Option<u32>, no_phone: bool },
    Ready { channel: Channel, heard_at: u32, asked_at: Option<u32> },
}

const SEARCHING: State = State::Searching { greeting: None, greeted_at: None, no_phone: false };

/// What the last frame from `next_frame` was, until `sent` tells how it went.
enum InHand {
    Nothing,
    Sync,
    Command(u16, Action),
}

pub struct Link {
    pairing: Option<Pairing>,
    number: u32,
    state: State,
    topic: Topic,
    sync_due: bool,
    command_due: Option<Action>,
    in_hand: InHand,
    retry_at: Option<u32>,
    tracker: CommandTracker,
    next_id: u16,
    /// About which command, and since when.
    notice: Option<(Notice, Action, u32)>,
    changed: bool,
}

impl Default for Link {
    fn default() -> Self {
        Self::new()
    }
}

impl Link {
    pub const fn new() -> Self {
        Link {
            pairing: None,
            number: 0,
            state: State::Off,
            topic: Topic::None,
            sync_due: false,
            command_due: None,
            in_hand: InHand::Nothing,
            retry_at: None,
            tracker: CommandTracker::new(),
            next_id: 1,
            notice: None,
            changed: false,
        }
    }

    /// Starts looking for the phone. The epoch must already be in storage: see `HelloId`.
    pub fn start(&mut self, pairing: Pairing) {
        self.pairing = Some(pairing);
        self.number = 0;
        self.end_session(0);
    }

    /// No phone any more.
    pub fn stop(&mut self) {
        self.pairing = None;
        self.end_session(0);
        self.notice = None;
    }

    pub fn status(&self) -> Status {
        match self.state {
            State::Off => Status::Off,
            State::Searching { no_phone: true, .. } => Status::NoPhone,
            State::Searching { .. } => Status::Searching,
            State::Ready { .. } => Status::Ready,
        }
    }

    /// The news about the last command, if it is one that the screen is about: the answer can come after the user went on.
    pub fn notice(&self, about: impl FnOnce(&Action) -> bool) -> Option<Notice> {
        self.notice.filter(|(_, action, _)| about(action)).map(|(notice, ..)| notice)
    }

    /// Whether a command is on its way to the phone, or its answer on the way back.
    pub fn is_waiting(&self) -> bool {
        self.command_due.is_some() || self.tracker.latest().is_some_and(|c| c.outcome == Outcome::Pending)
    }

    /// Whether something on the screen may be out of date; asking clears the flag.
    pub fn take_changed(&mut self) -> bool {
        core::mem::take(&mut self.changed)
    }

    /// The screen now shows this.
    pub fn show(&mut self, topic: Topic) {
        self.sync_due |= self.topic != topic;
        self.topic = topic;
    }

    /// The app is visible again. Messages were refused in the meantime, so what it knows is old.
    pub fn resumed(&mut self, now: u32) {
        self.sync_due = true;
        match &mut self.state {
            State::Searching { greeted_at, .. } => *greeted_at = None,
            State::Ready { heard_at, asked_at, .. } => (*heard_at, *asked_at) = (now, None),
            State::Off => {}
        }
    }

    /// The user asked for something. Without a session nothing happens: a command must not wait for the next one.
    pub fn command(&mut self, action: Action) {
        if self.status() == Status::Ready {
            self.command_due = Some(action);
        }
    }

    /// The frame to send now, if any. Every frame must be followed by a call to [`Link::sent`].
    pub fn next_frame(&mut self, now: u32) -> Option<Frame> {
        self.expire(now);
        let pairing = self.pairing.as_ref()?;
        match &mut self.state {
            State::Off => None,
            State::Searching { greeting, greeted_at, .. } => {
                if greeted_at.is_some_and(|at| now.wrapping_sub(at) < HELLO_EVERY_MS) {
                    return None;
                }
                let id = HelloId { epoch: pairing.epoch, number: self.number };
                // after 2^32 HELLOs in one run there is no unused id left
                self.number = self.number.checked_add(1)?;
                *greeted_at = Some(now);
                Some(*greeting.insert(Greeting::new(&pairing.key, id)).frame())
            }
            State::Ready { channel, heard_at, asked_at } => {
                if self.retry_at.is_some_and(|at| (at.wrapping_sub(now) as i32) > 0) {
                    return None;
                }
                self.retry_at = None;
                let message = if let Some(action) = self.command_due.take() {
                    let id = self.next_id;
                    self.next_id = id.checked_add(1).unwrap_or(1); // 0 is not a command id
                    self.in_hand = InHand::Command(id, action);
                    Message::Command { id, action }
                } else if core::mem::take(&mut self.sync_due) {
                    self.in_hand = InHand::Sync;
                    Message::Sync(self.topic)
                } else if asked_at.is_none() && now.wrapping_sub(*heard_at) >= PING_AFTER_MS {
                    self.in_hand = InHand::Nothing;
                    Message::Ping
                } else {
                    return None;
                };
                asked_at.get_or_insert(now);
                let frame = channel.seal(&message.encode());
                if frame.is_none() {
                    self.end_session(now);
                }
                frame
            }
        }
    }

    /// How the SDK took the frame that `next_frame` just gave.
    pub fn sent(&mut self, sent: Sent, now: u32) {
        let in_hand = core::mem::replace(&mut self.in_hand, InHand::Nothing);
        match sent {
            Sent::Queued => {
                if let State::Searching { no_phone, .. } = &mut self.state {
                    self.changed |= core::mem::take(no_phone);
                }
                if let InHand::Command(id, action) = in_hand {
                    self.tracker.sent(id, action);
                    self.tell(Notice::Requested, action, now);
                }
            }
            Sent::QueueFull => match in_hand {
                // not sent again: by the time there is room, the user may want something else
                InHand::Command(_, action) => self.tell(Notice::Busy, action, now),
                InHand::Sync => {
                    self.sync_due = true;
                    self.retry_at = Some(now.wrapping_add(RETRY_MS));
                }
                InHand::Nothing => {}
            },
            Sent::NoPhone => {
                self.end_session(now);
                if let State::Searching { greeted_at, no_phone, .. } = &mut self.state {
                    (*greeted_at, *no_phone) = (Some(now), true);
                }
            }
        }
    }

    /// Takes a message from the radio. Gives back the ones that are not about the connection itself.
    pub fn receive(&mut self, bytes: &[u8], now: u32) -> Option<Plain> {
        let key = &self.pairing.as_ref()?.key;
        match &mut self.state {
            State::Off => None,
            State::Searching { greeting, .. } => {
                let channel = greeting.as_ref()?.finish(key, bytes)?;
                self.state = State::Ready { channel, heard_at: now, asked_at: None };
                self.sync_due = true;
                self.changed = true;
                None
            }
            State::Ready { channel, heard_at, asked_at } => {
                let plain = channel.open(bytes).ok()?;
                (*heard_at, *asked_at) = (now, None);
                match Message::decode(plain.as_bytes()).ok()? {
                    Message::Ack { id, result } => {
                        self.acknowledged(id, result, now);
                        None
                    }
                    Message::Pong => None,
                    _ => Some(plain),
                }
            }
        }
    }

    /// Milliseconds until `next_frame` has something to do by itself.
    pub fn next_in(&self, now: u32) -> u32 {
        let left = |since: u32, wait: u32| wait.saturating_sub(now.wrapping_sub(since));
        let state = match &self.state {
            State::Off => u32::MAX,
            State::Searching { greeted_at, .. } => greeted_at.map_or(0, |at| left(at, HELLO_EVERY_MS)),
            State::Ready { heard_at, asked_at, .. } => {
                let quiet = asked_at.map_or_else(|| left(*heard_at, PING_AFTER_MS), |at| left(at, ANSWER_WITHIN_MS));
                let retry = self.retry_at.map_or(0, |at| (at.wrapping_sub(now) as i32).max(0) as u32);
                if self.sync_due || self.command_due.is_some() { retry.min(quiet) } else { quiet }
            }
        };
        let notice = match self.notice {
            None | Some((Notice::Requested, ..)) => u32::MAX,
            Some((_, _, at)) => left(at, NOTICE_MS),
        };
        state.min(notice)
    }

    fn acknowledged(&mut self, id: u16, result: AckResult, now: u32) {
        let latest = self.tracker.latest().filter(|c| c.id == id);
        if !self.tracker.acknowledged(id, result) {
            return;
        }
        let Some(latest) = latest else { return };
        match result {
            AckResult::Done if matches!(latest.action, Action::Reply { .. }) => {
                self.tell(Notice::Done, latest.action, now);
            }
            AckResult::Done => {
                self.notice = None;
                self.changed = true;
            }
            _ => self.tell(Notice::Refused(result), latest.action, now),
        }
    }

    fn expire(&mut self, now: u32) {
        if let State::Ready { asked_at: Some(at), .. } = self.state
            && now.wrapping_sub(at) >= ANSWER_WITHIN_MS
        {
            self.end_session(now);
        }
        if let Some((notice, _, at)) = self.notice
            && notice != Notice::Requested
            && now.wrapping_sub(at) >= NOTICE_MS
        {
            self.notice = None;
            self.changed = true;
        }
    }

    /// Forgets the session. Commands without an answer become unknown, and are never sent again.
    fn end_session(&mut self, now: u32) {
        self.state = if self.pairing.is_some() { SEARCHING } else { State::Off };
        self.command_due = None;
        self.retry_at = None;
        self.changed = true;
        self.tracker.session_ended();
        if let Some((Notice::Requested, action, _)) = self.notice
            && self.tracker.latest().is_some_and(|c| c.outcome == Outcome::Unknown)
        {
            self.tell(Notice::Unknown, action, now);
        }
    }

    fn tell(&mut self, notice: Notice, about: Action, now: u32) {
        self.notice = Some((notice, about, now));
        self.changed = true;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use cmflab_protocol::{Control, PairingKey, Playback, PlayerId, PlayerState, answer, read_hello};

    const NEXT: Action = Action::Music(PlayerId::Spotify, Control::Next);
    const MUSIC: Topic = Topic::Music(PlayerId::Metrolist);

    fn pairing() -> Pairing {
        Pairing { key: PairingKey::from_bytes([5; 32]), epoch: 3 }
    }

    /// The phone's end of a session.
    pub(crate) struct Phone(Channel);

    impl Phone {
        pub(crate) fn welcome(key: &PairingKey, hello: &Frame) -> (Frame, Phone) {
            assert!(read_hello(key, hello.as_bytes()).is_some());
            let (welcome, channel) = answer(key, hello.as_bytes(), &[1; 16]);
            (welcome, Phone(channel))
        }

        pub(crate) fn say(&mut self, message: Message) -> Frame {
            self.0.seal(&message.encode()).unwrap()
        }

        pub(crate) fn hear(&mut self, frame: Option<Frame>) -> Plain {
            self.0.open(frame.expect("nothing was sent").as_bytes()).expect("refused")
        }
    }

    fn started() -> Link {
        let mut link = Link::new();
        link.start(pairing());
        link
    }

    fn send(link: &mut Link, now: u32) -> Option<Frame> {
        let frame = link.next_frame(now)?;
        link.sent(Sent::Queued, now);
        Some(frame)
    }

    /// A session at time 0 whose first SYNC was answered.
    pub(crate) fn connected() -> (Link, Phone) {
        let mut link = started();
        let (welcome, mut phone) = Phone::welcome(&pairing().key, &send(&mut link, 0).unwrap());
        link.receive(welcome.as_bytes(), 0);
        assert_eq!(link.status(), Status::Ready);
        assert_eq!(Message::decode(phone.hear(send(&mut link, 0)).as_bytes()), Ok(Message::Sync(Topic::None)));
        link.receive(phone.say(Message::Pong).as_bytes(), 0);
        assert!(link.next_frame(0).is_none());
        (link, phone)
    }

    /// A link with a session, to draw screens with.
    pub(crate) fn ready() -> Link {
        connected().0
    }

    pub(crate) fn ordered(link: &mut Link, phone: &mut Phone, action: Action, now: u32) -> u16 {
        link.command(action);
        match Message::decode(phone.hear(send(link, now)).as_bytes()) {
            Ok(Message::Command { id, action: sent }) if sent == action => id,
            other => panic!("not that command: {other:?}"),
        }
    }

    #[test]
    fn hello_repeats_and_never_twice_the_same() {
        let mut link = started();
        let first = send(&mut link, 1000).unwrap();
        assert!(link.next_frame(1000 + HELLO_EVERY_MS - 1).is_none());
        assert_eq!(link.next_in(1500), HELLO_EVERY_MS - 500);
        let second = send(&mut link, 1000 + HELLO_EVERY_MS).unwrap();
        assert_ne!(first.as_bytes(), second.as_bytes());
        let id = |hello: Frame| read_hello(&pairing().key, hello.as_bytes()).unwrap();
        assert!(id(second) > id(first));
    }

    #[test]
    fn hello_survives_the_clock_wrapping() {
        let mut link = started();
        assert!(send(&mut link, u32::MAX - 100).is_some());
        assert_eq!(link.next_in(99), HELLO_EVERY_MS - 200);
    }

    #[test]
    fn nothing_is_sent_without_a_pairing() {
        let mut link = Link::new();
        assert!(link.next_frame(0).is_none());
        assert_eq!((link.status(), link.next_in(0)), (Status::Off, u32::MAX));
    }

    #[test]
    fn a_welcome_for_an_earlier_hello_is_refused() {
        let mut link = started();
        let old = send(&mut link, 0).unwrap();
        send(&mut link, HELLO_EVERY_MS).unwrap();
        link.receive(Phone::welcome(&pairing().key, &old).0.as_bytes(), HELLO_EVERY_MS);
        assert_eq!(link.status(), Status::Searching);
    }

    #[test]
    fn a_welcome_counts_once() {
        let mut link = started();
        let (welcome, mut phone) = Phone::welcome(&pairing().key, &send(&mut link, 0).unwrap());
        link.receive(welcome.as_bytes(), 0);
        phone.hear(send(&mut link, 0));
        link.receive(welcome.as_bytes(), 0);
        ordered(&mut link, &mut phone, NEXT, 0); // the counters did not start again
    }

    #[test]
    fn an_acknowledged_command_leaves_no_notice() {
        let (mut link, mut phone) = connected();
        let id = ordered(&mut link, &mut phone, NEXT, 0);
        assert_eq!(link.notice(|_| true), Some(Notice::Requested));
        link.receive(phone.say(Message::Ack { id, result: AckResult::Done }).as_bytes(), 100);
        assert_eq!(link.notice(|_| true), None);
    }

    #[test]
    fn a_refused_command_says_why_for_a_while() {
        let (mut link, mut phone) = connected();
        let id = ordered(&mut link, &mut phone, NEXT, 0);
        link.receive(phone.say(Message::Ack { id, result: AckResult::NoTarget }).as_bytes(), 100);
        assert_eq!(link.notice(|_| true), Some(Notice::Refused(AckResult::NoTarget)));
        assert_eq!(link.next_in(100), NOTICE_MS);
        link.next_frame(100 + NOTICE_MS);
        assert_eq!(link.notice(|_| true), None);
    }

    #[test]
    fn every_command_has_its_own_id() {
        let (mut link, mut phone) = connected();
        assert_eq!(ordered(&mut link, &mut phone, NEXT, 0), 1);
        assert_eq!(ordered(&mut link, &mut phone, NEXT, 0), 2);
        link.next_id = u16::MAX;
        assert_eq!(ordered(&mut link, &mut phone, NEXT, 0), u16::MAX);
        assert_eq!(ordered(&mut link, &mut phone, NEXT, 0), 1);
    }

    #[test]
    fn silence_after_a_command_makes_it_unknown_and_never_repeats_it() {
        let (mut link, mut phone) = connected();
        ordered(&mut link, &mut phone, NEXT, 0);
        assert!(link.next_frame(ANSWER_WITHIN_MS - 1).is_none());
        let hello = send(&mut link, ANSWER_WITHIN_MS).expect("a new HELLO");
        assert_eq!(link.notice(|_| true), Some(Notice::Unknown));

        let (welcome, mut phone) = Phone::welcome(&pairing().key, &hello);
        link.receive(welcome.as_bytes(), 5000);
        assert_eq!(Message::decode(phone.hear(send(&mut link, 5000)).as_bytes()), Ok(Message::Sync(Topic::None)));
        assert!(link.next_frame(5000).is_none());
    }

    #[test]
    fn quiet_phones_are_pinged() {
        let (mut link, mut phone) = connected();
        assert_eq!(link.next_in(0), PING_AFTER_MS);
        assert!(link.next_frame(PING_AFTER_MS - 1).is_none());
        let ping = phone.hear(send(&mut link, PING_AFTER_MS));
        assert_eq!(Message::decode(ping.as_bytes()), Ok(Message::Ping));
        link.receive(phone.say(Message::Pong).as_bytes(), PING_AFTER_MS + 50);
        assert_eq!(link.next_in(PING_AFTER_MS + 50), PING_AFTER_MS);
        assert_eq!(link.status(), Status::Ready);
    }

    #[test]
    fn a_phone_that_does_not_answer_the_ping_is_gone() {
        let (mut link, _) = connected();
        send(&mut link, PING_AFTER_MS).unwrap();
        assert_eq!(link.next_in(PING_AFTER_MS), ANSWER_WITHIN_MS);
        link.next_frame(PING_AFTER_MS + ANSWER_WITHIN_MS);
        assert_eq!(link.status(), Status::Searching);
    }

    #[test]
    fn strangers_do_not_keep_a_session_alive() {
        let (mut link, _) = connected();
        send(&mut link, PING_AFTER_MS).unwrap();
        link.receive(&[0xFF; 60], PING_AFTER_MS + 10);
        link.receive(b"CL\x02\x02 looks right but is not", PING_AFTER_MS + 10);
        assert_eq!(link.next_in(PING_AFTER_MS + 10), ANSWER_WITHIN_MS - 10);
    }

    #[test]
    fn a_failed_send_ends_the_session() {
        let (mut link, _) = connected();
        link.command(NEXT);
        link.next_frame(0).unwrap();
        link.sent(Sent::NoPhone, 0);
        assert_eq!(link.status(), Status::NoPhone);
        link.command(NEXT);
        assert!(link.next_frame(10).is_none(), "a command must not wait for the next connection");
        assert_eq!(link.next_in(0), HELLO_EVERY_MS, "no busy loop while nobody listens");
    }

    #[test]
    fn a_full_queue_drops_the_command_and_keeps_the_sync() {
        let (mut link, mut phone) = connected();
        link.command(NEXT);
        link.next_frame(0).unwrap();
        link.sent(Sent::QueueFull, 0);
        assert_eq!((link.status(), link.notice(|_| true)), (Status::Ready, Some(Notice::Busy)));
        assert!(link.next_frame(1).is_none());

        link.show(MUSIC);
        link.next_frame(1).unwrap();
        link.sent(Sent::QueueFull, 1);
        assert!(link.next_frame(2).is_none());
        assert_eq!(link.next_in(1), RETRY_MS);
        let sync = phone.hear(send(&mut link, 1 + RETRY_MS));
        assert_eq!(Message::decode(sync.as_bytes()), Ok(Message::Sync(MUSIC)));
    }

    #[test]
    fn showing_and_resuming_ask_for_the_state() {
        let (mut link, mut phone) = connected();
        link.show(MUSIC);
        assert_eq!(link.next_in(0), 0);
        assert_eq!(Message::decode(phone.hear(send(&mut link, 0)).as_bytes()), Ok(Message::Sync(MUSIC)));
        link.show(MUSIC);
        assert!(link.next_frame(0).is_none());
        // an hour later, hidden all the time: the silence is not the phone's fault
        link.resumed(3_600_000);
        assert_eq!(link.status(), Status::Ready);
        assert!(send(&mut link, 3_600_000).is_some());
    }

    #[test]
    fn other_messages_are_passed_on() {
        let (mut link, mut phone) = connected();
        let state = Message::Player(PlayerState {
            playback: Playback::Playing,
            title: "T",
            artist: "A",
            ..PlayerState::none(PlayerId::Spotify)
        });
        let plain = link.receive(phone.say(state).as_bytes(), 0).unwrap();
        assert_eq!(Message::decode(plain.as_bytes()), Ok(state));
    }
}
