//! CMF Lab on the watch: one app with a launcher, music, messages, map and settings, so that they share one pairing.
//!
//! [`app`] decides and draws through the SDK's `Surface`; [`link`] keeps the connection; [`run`] connects them to the
//! watch. Only `run` touches the SDK's `Api`, so everything else runs in ordinary tests on a computer.
#![cfg_attr(not(test), no_std)]

pub mod app;
mod chats;
mod launcher;
pub mod link;
mod map;
mod music;
mod pairing;
mod settings;
mod store;
mod ui;

use app::{App, Input};
use cmf_wp2_app::{Api, BUTTON, MSG_MAX, PAUSE, RESUME, TOUCH_DOWN, TOUCH_MOVE, TOUCH_UP};
use cmf_wp2_ui::haptic::{self, Motor};
use link::Sent;

// Api::send, docs/abi-1.1.md in the SDK
const OUTBOX_FULL: i32 = -11;

/// Runs until the user leaves the app. Returns its exit code.
pub fn run(api: &'static Api) -> i32 {
    api.own_back(true);
    // An older loader has no moves. Then only the back swipe can cancel a tap.
    api.touch_moves(true);

    let mut buf = [0; store::LEN];
    let stored = usize::try_from(api.load(&mut buf)).ok();
    let mut app = App::new(stored.map(|len| &buf[..len]));
    let mut motor = Motor::new(api);
    let mut stay_on = false;

    while !app.is_over() {
        if let Some(bytes) = app.to_save() {
            app.saved(api.save(&bytes) == 0);
        }
        let mut buf = [0; MSG_MAX];
        while let Some(message) = api.recv(&mut buf) {
            app.receive(message, api.now());
        }
        while let Some(frame) = app.next_frame(api.now()) {
            let sent = match api.send(frame.as_bytes()) {
                0 => Sent::Queued,
                OUTBOX_FULL => Sent::QueueFull,
                _ => Sent::NoPhone,
            };
            app.sent(sent, api.now());
        }
        if app.stay_on() != stay_on {
            stay_on = !stay_on;
            api.keep_screen_on(stay_on);
        }
        if app.take_tap() {
            motor.play(haptic::TICK);
        }
        if app.take_dirty() {
            app.draw(&mut &*api);
            api.show();
        }

        motor.update();
        let sleep = app.sleep(api.now()).min(motor.wait().unwrap_or(u32::MAX));
        let Some(event) = api.event(sleep) else { continue };
        let (x, y) = (event.x.into(), event.y.into());
        let input = match event.kind {
            TOUCH_DOWN => Input::Down(x, y),
            TOUCH_MOVE => Input::Move(x, y),
            TOUCH_UP => Input::Up,
            BUTTON => Input::Back,
            PAUSE => {
                motor.off();
                Input::Hidden
            }
            RESUME => Input::Shown,
            // MESSAGE only wakes the loop: recv() above empties the inbox.
            _ => continue,
        };
        app.input(input, api.now());
    }
    0
}
