//! What became of the commands the watch sent.
//!
//! `Api::send` returning 0 means a command is queued, not that the phone ran it. This type keeps the difference: a
//! command is pending until its ACK arrives, and its outcome is unknown if the session ends first. Nothing here ever
//! sends a command again ("Delivery rules" in `protocol/README.md`).

use crate::{AckResult, Action};

/// How many commands are remembered. The SDK's outgoing queue holds as many.
pub const TRACKED_MAX: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Sent, no answer yet.
    Pending,
    /// The phone answered.
    Confirmed(AckResult),
    /// The session ended before an answer. The command may or may not have run.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tracked {
    pub id: u16,
    pub action: Action,
    pub outcome: Outcome,
}

#[derive(Default)]
pub struct CommandTracker {
    // Oldest first; empty places are at the end.
    commands: [Option<Tracked>; TRACKED_MAX],
}

impl CommandTracker {
    pub const fn new() -> Self {
        CommandTracker { commands: [None; TRACKED_MAX] }
    }

    /// Remembers a command that was just queued, as pending. With no place left, the oldest one is forgotten.
    pub fn sent(&mut self, id: u16, action: Action) {
        let free = self.commands.iter().position(Option::is_none).unwrap_or_else(|| {
            self.commands.rotate_left(1);
            TRACKED_MAX - 1
        });
        self.commands[free] = Some(Tracked { id, action, outcome: Outcome::Pending });
    }

    /// An ACK arrived. Returns whether it settled a pending command: an unknown id, a repeated ACK and an ACK for a
    /// command whose outcome is already unknown change nothing.
    pub fn acknowledged(&mut self, id: u16, result: AckResult) -> bool {
        let pending = self.commands.iter_mut().flatten().find(|c| c.id == id && c.outcome == Outcome::Pending);
        let Some(command) = pending else { return false };
        command.outcome = Outcome::Confirmed(result);
        true
    }

    /// The link dropped, or the phone opened another session. Pending commands will never be answered.
    pub fn session_ended(&mut self) {
        for command in self.commands.iter_mut().flatten().filter(|c| c.outcome == Outcome::Pending) {
            command.outcome = Outcome::Unknown;
        }
    }

    pub fn outcome(&self, id: u16) -> Option<Outcome> {
        self.commands.iter().flatten().find(|c| c.id == id).map(|c| c.outcome)
    }

    /// The most recent command, for the line at the bottom of the screen.
    pub fn latest(&self) -> Option<Tracked> {
        self.commands.iter().flatten().last().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Control, PlayerId};

    const PLAY: Action = Action::Music(PlayerId::Spotify, Control::Play);
    const PAUSE: Action = Action::Music(PlayerId::Spotify, Control::Pause);
    const NEXT: Action = Action::Music(PlayerId::Spotify, Control::Next);

    #[test]
    fn a_sent_command_is_pending() {
        let mut tracker = CommandTracker::new();
        tracker.sent(1, NEXT);
        assert_eq!(tracker.outcome(1), Some(Outcome::Pending));
        assert_eq!(tracker.outcome(2), None);
    }

    #[test]
    fn an_ack_confirms_only_its_command() {
        let mut tracker = CommandTracker::new();
        tracker.sent(1, NEXT);
        tracker.sent(2, PAUSE);
        assert!(tracker.acknowledged(2, AckResult::NoTarget));
        assert_eq!(tracker.outcome(1), Some(Outcome::Pending));
        assert_eq!(tracker.outcome(2), Some(Outcome::Confirmed(AckResult::NoTarget)));
    }

    #[test]
    fn an_ack_for_an_unknown_id_changes_nothing() {
        let mut tracker = CommandTracker::new();
        tracker.sent(1, NEXT);
        assert!(!tracker.acknowledged(9, AckResult::Done));
        assert_eq!(tracker.outcome(1), Some(Outcome::Pending));
        assert_eq!(tracker.outcome(9), None);
    }

    #[test]
    fn a_repeated_ack_keeps_the_first_result() {
        let mut tracker = CommandTracker::new();
        tracker.sent(1, NEXT);
        assert!(tracker.acknowledged(1, AckResult::Done));
        assert!(!tracker.acknowledged(1, AckResult::Failed));
        assert_eq!(tracker.outcome(1), Some(Outcome::Confirmed(AckResult::Done)));
    }

    #[test]
    fn the_end_of_a_session_makes_only_pending_commands_unknown() {
        let mut tracker = CommandTracker::new();
        tracker.sent(1, PLAY);
        tracker.sent(2, NEXT);
        tracker.acknowledged(1, AckResult::Done);
        tracker.session_ended();
        assert_eq!(tracker.outcome(1), Some(Outcome::Confirmed(AckResult::Done)));
        assert_eq!(tracker.outcome(2), Some(Outcome::Unknown));
    }

    #[test]
    fn a_late_ack_does_not_settle_an_unknown_command() {
        let mut tracker = CommandTracker::new();
        tracker.sent(1, NEXT);
        tracker.session_ended();
        assert!(!tracker.acknowledged(1, AckResult::Done));
        assert_eq!(tracker.outcome(1), Some(Outcome::Unknown));
    }

    #[test]
    fn a_full_tracker_forgets_the_oldest_command() {
        let mut tracker = CommandTracker::new();
        for id in 1..=TRACKED_MAX as u16 + 1 {
            tracker.sent(id, NEXT);
        }
        assert_eq!(tracker.outcome(1), None);
        assert_eq!(tracker.outcome(2), Some(Outcome::Pending));
        assert_eq!(tracker.outcome(TRACKED_MAX as u16 + 1), Some(Outcome::Pending));
    }

    #[test]
    fn the_latest_command_is_the_last_one_sent() {
        let mut tracker = CommandTracker::new();
        assert_eq!(tracker.latest(), None);
        tracker.sent(1, PLAY);
        tracker.sent(2, NEXT);
        tracker.acknowledged(1, AckResult::Done);
        assert_eq!(tracker.latest(), Some(Tracked { id: 2, action: NEXT, outcome: Outcome::Pending }));
    }
}
