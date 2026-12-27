//! Music remote: shows what the phone plays and sends it play, pause, next and previous.
//!
//! [`remote`] decides, [`view`] draws, and [`run`] connects both to the watch. The first two never touch the SDK's
//! `Api`, so they run in ordinary tests on a computer.
#![cfg_attr(not(test), no_std)]

pub mod remote;
mod text;
pub mod view;

use cmf_wp2_app::{Api, BUTTON, MSG_MAX, PAUSE, RESUME, TOUCH_DOWN, TOUCH_UP};
use cmflab_protocol::Frame;
use remote::{Remote, Sent};

// Api::send, docs/abi-1.1.md in the SDK
const OUTBOX_FULL: i32 = -11;

/// Runs until the user leaves the app. Returns its exit code.
pub fn run(api: &'static Api) -> i32 {
    let mut remote = Remote::new();
    let mut visible = true;
    loop {
        let mut buf = [0; MSG_MAX];
        while let Some(message) = api.recv(&mut buf) {
            remote.receive(message);
        }
        if visible {
            if let Some(hello) = remote.greet(api.now()) {
                remote.sent(send(api, &hello));
            }
            if remote.take_dirty() {
                view::draw(&mut &*api, &remote);
                api.show();
            }
        }

        let timeout = if visible { remote.next_greeting_in(api.now()) } else { u32::MAX };
        let Some(event) = api.event(timeout) else { continue };
        match event.kind {
            BUTTON => return 0,
            PAUSE => visible = false,
            RESUME => {
                visible = true;
                remote.resumed();
            }
            TOUCH_DOWN => remote.press(event.x.into(), event.y.into()),
            TOUCH_UP => {
                if let Some(command) = remote.release(event.x.into(), event.y.into()) {
                    remote.sent(send(api, &command));
                }
            }
            // MESSAGE only wakes the loop: recv() above empties the inbox.
            _ => {}
        }
    }
}

fn send(api: &Api, frame: &Frame) -> Sent {
    match api.send(frame.as_bytes()) {
        0 => Sent::Queued,
        OUTBOX_FULL => Sent::QueueFull,
        _ => Sent::NoPhone,
    }
}
