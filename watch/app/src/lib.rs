//! CMF Lab on the watch: one app with a launcher, music, messages, map and settings, so that they share one pairing.
//!
//! [`app`] decides and draws through the SDK's `Surface`; [`link`] keeps the connection; [`run`] connects them to the
//! watch. Only `run` touches the SDK's `Api`, so everything else runs in ordinary tests on a computer.
#![cfg_attr(not(test), no_std)]

pub mod app;
mod chats;
mod cover;
#[rustfmt::skip]
mod glyphs;
mod keyboard;
mod launcher;
pub mod link;
mod map;
mod music;
mod paint;
mod pairing;
mod settings;
mod store;
mod ui;
mod words;

use app::{App, Clock, Input};
use core::cell::UnsafeCell;

#[cfg(not(wp2_sim))]
use cmf_wp2_app::memory::Memory;
use cmf_wp2_app::{Api, BUTTON, CROWN, MSG_MAX, PAUSE, RESUME, TOUCH_DOWN, TOUCH_MOVE, TOUCH_UP};
use cmf_wp2_ui::haptic::{self, Motor};
use cmflab_protocol::COVER_LEN;
use link::Sent;

// Api::send, docs/abi-1.1.md in the SDK
const OUTBOX_FULL: i32 = -11;

/// The state takes about 5 KiB. The stack has 8 KiB and no guard, so it lives here, as the SDK's guide advises.
struct State(UnsafeCell<App>);

// SAFETY: a watch app has one thread, and `run` is the only function that uses it.
unsafe impl Sync for State {}

static STATE: State = State(UnsafeCell::new(App::new()));

/// Room for a cover, until the app ends. None from an older loader, or if the watch has too little to spare.
#[cfg(not(wp2_sim))]
#[allow(clippy::mut_from_ref)] // the memory is the loader's, not a part of its table
fn borrow(api: &'static Api) -> Option<&'static mut [u8]> {
    let (start, len) = Memory::open(api).ok()?.take(COVER_LEN..=COVER_LEN).ok()?.into_raw_parts();
    // SAFETY: the loader keeps this block for the app until it is unloaded, and nobody else has its address.
    Some(unsafe { core::slice::from_raw_parts_mut(start, len) })
}

/// The simulator lends no memory, but has enough of its own.
#[cfg(wp2_sim)]
fn borrow(_: &'static Api) -> Option<&'static mut [u8]> {
    static mut MEMORY: [u8; COVER_LEN] = [0; COVER_LEN];
    // SAFETY: `run` asks once.
    Some(unsafe { &mut *core::ptr::addr_of_mut!(MEMORY) })
}

/// Runs until the user leaves the app. Returns its exit code.
pub fn run(api: &'static Api) -> i32 {
    api.own_back(true);
    // An older loader has no moves. Then only the back swipe can cancel a tap.
    api.touch_moves(true);

    let mut buf = [0; store::LEN];
    let stored = usize::try_from(api.load(&mut buf)).ok();
    // SAFETY: the loader starts `run` once and loads the statics anew every time, so this is the only reference.
    let app = unsafe { &mut *STATE.0.get() };
    app.start(stored.map(|len| &buf[..len]));
    // The design has its own place for the time. An older loader, and the simulator, keep theirs above it.
    app.set_own_time(api.status_bar(false) == 0);
    if let Some(memory) = borrow(api) {
        app.set_cover_store(memory);
    }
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
        app.set_clock(api.time().map(|t| Clock { hour: t.hour, minute: t.minute, second: t.second }));
        let now = api.now();
        if app.take_dirty() {
            app.draw(&mut &*api, now);
            api.show();
        } else if app.take_progress(now) {
            app.draw_progress(&mut &*api, now);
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
            CROWN => Input::Turn(event.delta.into()),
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
