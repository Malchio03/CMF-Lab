//! The map: the next turn, and the lines the phone drew around the user.

use crate::app::Clock;
use crate::glyphs::{DESTINATION, LARGE, POSITION, RIGHT, ROUNDABOUT, SHARP, SLIGHT, STRAIGHT, U_TURN, USER};
use crate::link::{Link, Notice, Status};
use crate::paint::Ink;
use crate::ui::{ACCENT, Area, BACKGROUND, Label, Look, MUTED, TEXT, WARNING, clear, header, line, number};
use crate::words;
use cmf_wp2_ui::{C, Rgb, SIZE, Surface, draw as shape};
use cmflab_protocol::{
    Action, Directions, LINES_MAX, Lines, MAP_PARTS_MAX, MINUTES_UNKNOWN, Message, Navigation, STREET_MAX, Text, Turn,
};

/// What the phone told about the trip.
pub struct Map {
    /// None until the phone has answered.
    state: Option<Navigation>,
    turn: Turn,
    distance: u16,
    minutes: u16,
    street: Text<STREET_MAX>,
    shown: Sketch,
    /// The next map, while its parts arrive: half a map is never on the screen.
    coming: Sketch,
    next_part: u8,
}

struct Sketch {
    bytes: [u8; LINES_MAX * MAP_PARTS_MAX],
    len: usize,
}

impl Sketch {
    const EMPTY: Sketch = Sketch { bytes: [0; LINES_MAX * MAP_PARTS_MAX], len: 0 };

    fn push(&mut self, lines: &[u8]) {
        if let Some(place) = self.bytes.get_mut(self.len..self.len + lines.len()) {
            place.copy_from_slice(lines);
            self.len += lines.len();
        }
    }

    fn lines(&self) -> Lines<'_> {
        Lines::parse(&self.bytes[..self.len]).unwrap_or_default()
    }
}

impl Map {
    pub const fn new() -> Self {
        Map {
            state: None,
            turn: Turn::Straight,
            distance: 0,
            minutes: 0,
            street: Text::new(),
            shown: Sketch::EMPTY,
            coming: Sketch::EMPTY,
            next_part: 0,
        }
    }

    /// Whether the phone looks for the way to a new destination.
    pub fn is_starting(&self) -> bool {
        self.state == Some(Navigation::Searching)
    }

    /// Whether there is a trip that the user can end.
    pub fn is_trip(&self) -> bool {
        self.state.is_some_and(|state| state != Navigation::Idle)
    }

    #[cfg(test)]
    pub(crate) fn is_known(&self) -> bool {
        self.state.is_some()
    }

    /// Whether the screen looks different now.
    pub fn take(&mut self, message: &Message) -> bool {
        match *message {
            Message::Directions(Directions { state, turn, distance, minutes, street, .. }) => {
                (self.state, self.turn) = (Some(state), turn);
                (self.distance, self.minutes) = (distance, minutes);
                self.street = Text::of(street);
                self.next_part = 0; // its map follows
                true
            }
            Message::Map { part, parts, lines } if part == self.next_part => {
                if part == 0 {
                    self.coming.len = 0;
                }
                self.coming.push(lines.as_bytes());
                self.next_part += 1;
                let complete = self.next_part >= parts;
                if complete {
                    core::mem::swap(&mut self.shown, &mut self.coming);
                    self.next_part = 0;
                }
                complete
            }
            // a part before it was lost: the old map stays until a whole one comes
            _ => false,
        }
    }
}

/// Where the user is on the screen. The phone knows how much of the map can be seen: MapSketch.kt.
const USER_Y: i32 = 304;
const MAP_TOP: i32 = 204;
const MAP_BOTTOM: i32 = 336;
/// Pixels in a unit of the map.
const UNIT: i32 = 2;

const STREET: Rgb = Rgb(0x30, 0x30, 0x30);
const STREET_W: i32 = 9;
const ROUTE_W: i32 = 9;

const SIGN_Y: i32 = 108;
const STREET_Y: i32 = 158;
const TURN_Y: i32 = 185;
const ARRIVAL_Y: i32 = 354;
/// Ends the trip.
pub const END: Area = Area { x: C, y: 401, w: 200, h: 50 };

/// `confirm`: whether the user tapped "end" once already.
pub fn draw(s: &mut impl Surface, link: &Link, map: &Map, clock: Option<Clock>, confirm: bool, pressed: bool) {
    clear(s);
    let state = map.state.filter(|_| link.status() == Status::Ready);
    if let Some(Navigation::Underway | Navigation::OffRoute) = state {
        draw_lines(s, map.shown.lines());
        // lines are wider than the points between which they run
        s.rect(0, 0, SIZE, MAP_TOP, BACKGROUND.rgb565());
        s.rect(0, MAP_BOTTOM, SIZE, SIZE - MAP_BOTTOM, BACKGROUND.rgb565());
    }
    header(s, link.status(), words::MAPS);
    let Some(state) = state else { return };
    let name = map.street.as_str();
    let white = Ink(TEXT, BACKGROUND);
    match state {
        Navigation::Idle => {
            POSITION.centred(s, C, 150, white);
            words(s, words::CHOOSE, TEXT);
            line(s, 380, words::MAP_DATA, 300, MUTED);
        }
        Navigation::Searching => {
            POSITION.centred(s, C, 150, white);
            words(s, [words::FINDING, name], TEXT);
        }
        Navigation::Failed => {
            POSITION.centred(s, C, 150, Ink(WARNING, BACKGROUND));
            words(s, [words::NO_WAY, name], WARNING);
            line(s, 310, words::TRYING_AGAIN, 300, MUTED);
        }
        Navigation::Arrived => {
            DESTINATION.centred(s, C, 150, Ink(ACCENT, BACKGROUND));
            words(s, [words::ARRIVED, name], ACCENT);
        }
        Navigation::Underway => {
            draw_next(s, map);
            draw_rest(s, link, map, clock);
        }
        Navigation::OffRoute => {
            LARGE.line(s, SIGN_Y, words::OFF_ROUTE, 340, Ink(WARNING, BACKGROUND));
            line(s, STREET_Y, words::REROUTING, 340, MUTED);
            draw_rest(s, link, map, clock);
        }
    }
    if map.is_trip() {
        let (label, look) = if confirm { (words::CONFIRM, Look::Main) } else { (words::END, Look::Final) };
        END.pill(s, label, look, pressed);
    }
}

fn words(s: &mut impl Surface, lines: [&str; 2], colour: Rgb) {
    line(s, 222, lines[0], 380, colour);
    line(s, 254, lines[1], 380, TEXT);
}

/// The next turn: its sign, how far it is, into which street, and in words.
fn draw_next(s: &mut impl Surface, map: &Map) {
    const SIGN_W: i32 = 72;
    const GAP: i32 = 20;
    let distance = if map.distance == 0 { Label::new() } else { metres(map.distance.into()) };
    // each is in the middle if the other is missing
    let sign_w = match (map.turn, map.distance) {
        (Turn::Unknown, _) => 0,
        (_, 0) => SIGN_W,
        _ => SIGN_W + GAP,
    };
    // without a map its place is free
    let down = if map.shown.len == 0 { 50 } else { 0 };
    let left = C - (sign_w + LARGE.width(distance.as_str())) / 2;
    draw_turn(s, left + SIGN_W / 2, SIGN_Y + down, map.turn);
    LARGE.draw(s, left + sign_w, SIGN_Y + down, distance.as_str(), Ink(TEXT, BACKGROUND));
    line(s, STREET_Y + down, map.street.as_str(), 360, TEXT);
    line(s, TURN_Y + down, words::TURNS[map.turn as usize], 380, MUTED);
}

/// When the user arrives, or what became of the wish to end the trip.
fn draw_rest(s: &mut impl Surface, link: &Link, map: &Map, clock: Option<Clock>) {
    let warning = match link.notice(|action| *action == Action::EndTrip) {
        Some(Notice::Busy) => words::BUSY,
        Some(Notice::Unknown) => words::NO_ANSWER,
        Some(Notice::Refused(_)) => words::FAILED,
        None | Some(Notice::Requested | Notice::Done) => {
            if map.minutes != MINUTES_UNKNOWN {
                line(s, ARRIVAL_Y, arrival(map.minutes, clock).as_str(), 340, MUTED);
            }
            return;
        }
    };
    line(s, ARRIVAL_Y, warning, 340, WARNING);
}

/// As "Arrivo 18:42 • 8 min".
fn arrival(minutes: u16, clock: Option<Clock>) -> Label {
    let mut text = Label::new();
    if let Some(clock) = clock {
        text.push(words::ARRIVAL);
        clock.after(minutes).write(&mut text);
        text.push(" • ");
    }
    if minutes >= 60 {
        number(&mut text, (minutes / 60).into());
        text.push(" h ");
    }
    number(&mut text, (minutes % 60).into());
    text.push(" min");
    text
}

fn draw_lines(s: &mut impl Surface, lines: Lines) {
    if lines.as_bytes().is_empty() {
        return; // another app knows the way, or the map is still to come
    }
    // the phone puts the route first, so that it always fits; here it has to lie on top
    let mut end = None;
    for route in [false, true] {
        for (_, points) in lines.iter().filter(|line| line.0 == route) {
            let (w, colour) = if route { (ROUTE_W, ACCENT) } else { (STREET_W, STREET) };
            let mut before = None;
            for (x, y) in points {
                let (x, y) = (C + UNIT * i32::from(x), USER_Y + UNIT * i32::from(y));
                if let Some((x0, y0)) = before {
                    shape::line(s, x0, y0, x, y, w, colour, BACKGROUND);
                    shape::disc(s, x0, y0, w / 2, colour, colour); // closes the gap in the bend
                    if route && (x0, y0) != (x, y) {
                        end = Some(((x0, y0), (x, y)));
                    }
                }
                before = Some((x, y));
            }
        }
    }
    if let Some((from, to)) = end {
        draw_head(s, from, to);
    }
    USER.centred(s, C, USER_Y + 4, Ink(TEXT, BACKGROUND));
}

/// The arrowhead where the route leaves the map.
fn draw_head(s: &mut impl Surface, from: (i32, i32), to: (i32, i32)) {
    const SIZE: i32 = 13;
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = (dx * dx + dy * dy).isqrt().max(1);
    for side in [1, -1] {
        // back and to the side by the same amount: 45 degrees
        let x = to.0 - (dx + side * dy) * SIZE / length;
        let y = to.1 - (dy - side * dx) * SIZE / length;
        shape::line(s, to.0, to.1, x, y, ROUTE_W, ACCENT, BACKGROUND);
        shape::disc(s, x, y, ROUTE_W / 2, ACCENT, ACCENT);
    }
    shape::disc(s, to.0, to.1, ROUTE_W / 2, ACCENT, ACCENT);
}

/// The sign for a turn, about 72 px wide and high.
fn draw_turn(s: &mut impl Surface, x: i32, y: i32, turn: Turn) {
    let ink = Ink(TEXT, BACKGROUND);
    match turn {
        Turn::Straight => STRAIGHT.centred(s, x, y, ink),
        Turn::SlightRight => SLIGHT.centred(s, x, y, ink),
        Turn::Right => RIGHT.centred(s, x, y, ink),
        Turn::SharpRight => SHARP.centred(s, x, y, ink),
        Turn::SlightLeft => SLIGHT.mirrored(s, x, y, ink),
        Turn::Left => RIGHT.mirrored(s, x, y, ink),
        Turn::SharpLeft => SHARP.mirrored(s, x, y, ink),
        Turn::UTurn => U_TURN.centred(s, x, y, ink),
        // where one drives on the right, one goes round against the clock
        Turn::Roundabout => ROUNDABOUT.mirrored(s, x, y, ink),
        Turn::Arrive => DESTINATION.centred(s, x, y, ink),
        Turn::Unknown => {}
    }
}

/// A distance as the user needs it: nobody walks 123 m to the metre.
fn metres(value: u32) -> Label {
    let mut text = Text::new();
    match value {
        0..1000 => {
            number(&mut text, (value + 5) / 10 * 10);
            text.push(" m");
        }
        1000..10_000 => {
            number(&mut text, value / 1000);
            text.push(",");
            number(&mut text, value % 1000 / 100);
            text.push(" km");
        }
        _ => {
            number(&mut text, value / 1000);
            text.push(" km");
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::tests::ready;
    use crate::ui::tests::assert_on_the_panel;
    use cmf_wp2_ui::{Count, Fb};

    const CLOCK: Option<Clock> = Some(Clock { hour: 23, minute: 58, second: 0 });

    fn directions(state: Navigation) -> Message<'static> {
        let street = "Wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww";
        Message::Directions(Directions {
            state,
            distance: 9999,
            remaining: 9999,
            minutes: 659,
            street,
            ..Directions::default()
        })
    }

    fn part(part: u8, parts: u8, bytes: &[u8]) -> Message<'_> {
        Message::Map { part, parts, lines: Lines::parse(bytes).unwrap() }
    }

    const UP: &[u8] = &[0x82, 0, 0, 0, 0xEC];
    const LEFT: &[u8] = &[2, 0, 0, 0xEC, 0];

    #[test]
    fn a_map_is_shown_when_it_is_whole() {
        let mut map = Map::new();
        assert!(map.take(&directions(Navigation::Underway)));
        assert!(!map.take(&part(0, 2, UP)));
        assert_eq!(map.shown.lines().as_bytes(), b"");
        assert!(map.take(&part(1, 2, LEFT)));
        assert_eq!(map.shown.lines().as_bytes(), [UP, LEFT].concat());
        assert!(map.take(&part(0, 1, LEFT)));
        assert_eq!(map.shown.lines().as_bytes(), LEFT);
        assert!(map.take(&Message::Map { part: 0, parts: 0, lines: Lines::default() }));
        assert_eq!(map.shown.lines().as_bytes(), b"");
    }

    #[test]
    fn a_map_with_a_part_missing_is_not_shown() {
        let mut map = Map::new();
        map.take(&part(0, 1, UP));
        assert!(!map.take(&part(0, 3, LEFT)));
        assert!(!map.take(&part(2, 3, LEFT)), "part 1 was lost");
        assert_eq!(map.shown.lines().as_bytes(), UP);
        assert!(map.take(&directions(Navigation::Underway)));
        assert!(!map.take(&part(1, 3, LEFT)), "nor may it be joined to the next map");
        assert!(map.take(&part(0, 1, LEFT)));
        assert_eq!(map.shown.lines().as_bytes(), LEFT);
    }

    #[test]
    fn distances_are_short() {
        for (value, text) in [
            (0, "0 m"),
            (4, "0 m"),
            (123, "120 m"),
            (999, "1000 m"),
            (1000, "1,0 km"),
            (9999, "9,9 km"),
            (65535, "65 km"),
        ] {
            assert_eq!(metres(value).as_str(), text);
        }
    }

    #[test]
    fn every_state_fits_on_the_round_panel() {
        use Navigation::*;
        let link = ready();
        for state in [Idle, Searching, Underway, OffRoute, Arrived, Failed] {
            let mut map = Map::new();
            map.take(&directions(state));
            assert_on_the_panel(|s| draw(s, &link, &map, CLOCK, true, true));
        }
        assert_on_the_panel(|s| draw(s, &link, &Map::new(), None, false, false));
        assert_on_the_panel(|s| draw(s, &Link::new(), &Map::new(), CLOCK, false, false));
    }

    #[test]
    fn every_known_turn_has_words_and_a_sign() {
        use Turn::*;
        let turns =
            [Straight, SlightLeft, Left, SharpLeft, SlightRight, Right, SharpRight, UTurn, Roundabout, Arrive, Unknown];
        assert_eq!(turns.map(|turn| turn as usize), core::array::from_fn(|i| i), "the order of words::TURNS");
        for turn in turns {
            let left = words::TURNS[turn as usize].contains("sinistra");
            assert_eq!(left, matches!(turn, SlightLeft | Left | SharpLeft));
            if turn != Unknown {
                assert_on_the_panel(|s| draw_turn(s, C, C, turn));
            }
        }
    }

    #[test]
    fn what_the_phone_does_not_know_is_left_out() {
        let known = Directions { state: Navigation::Underway, turn: Turn::Left, distance: 90, ..Directions::default() };
        let rows = |directions| {
            let mut map = Map::new();
            map.take(&Message::Directions(directions));
            let mut pixels = vec![0u16; (SIZE * SIZE) as usize];
            draw(&mut Fb::new(&mut pixels), &ready(), &map, CLOCK, false, false);
            let empty = |y: i32| pixels[(y * SIZE) as usize..][..SIZE as usize].iter().all(|p| *p == pixels[0]);
            [SIGN_Y + 50, ARRIVAL_Y, USER_Y].map(|y| !empty(y))
        };
        assert_eq!(rows(known), [true, true, false], "no map: the user is not drawn in the void");
        assert_eq!(rows(Directions { distance: 0, ..known }), [true, true, false]);
        assert_eq!(rows(Directions { turn: Turn::Unknown, ..known }), [true, true, false]);
        let nothing = Directions { turn: Turn::Unknown, distance: 0, minutes: MINUTES_UNKNOWN, ..known };
        assert_eq!(rows(nothing), [false; 3]);
    }

    #[test]
    fn the_arrival_is_told_to_its_end() {
        assert_eq!(arrival(8, CLOCK).as_str(), "Arrivo 00:06 • 8 min");
        assert_eq!(arrival(59 * 60 + 59, CLOCK).as_str(), "Arrivo 11:57 • 59 h 59 min");
        assert_eq!(arrival(u16::MAX - 1, CLOCK).as_str(), "Arrivo 12:12 • 1092 h 14 min");
        assert_eq!(arrival(61, None).as_str(), "1 h 1 min");
    }

    #[test]
    fn only_a_trip_can_be_ended() {
        let mut map = Map::new();
        assert!(!map.is_trip());
        map.take(&directions(Navigation::Idle));
        assert!(!map.is_trip());
        map.take(&directions(Navigation::Failed));
        assert!(map.is_trip());
    }

    #[test]
    fn lines_stay_between_the_words() {
        let mut map = Map::new();
        map.take(&directions(Navigation::Underway));
        let picture = |map: &Map| {
            let mut pixels = vec![0u16; (SIZE * SIZE) as usize];
            draw(&mut Fb::new(&mut pixels), &ready(), map, CLOCK, false, false);
            pixels
        };
        map.take(&part(0, 1, &[2, 0, 0, 0, 0])); // the words have another place if there is no map
        let without = picture(&map);
        map.take(&part(0, 1, &[0x82, 0, 0, 0, 0x80, 3, 0x80, 0x80, 127, 127, 0x80, 127]));
        let with = picture(&map);
        let rows: Vec<_> = (0..SIZE)
            .filter(|y| (0..SIZE).any(|x| with[(y * SIZE + x) as usize] != without[(y * SIZE + x) as usize]))
            .collect();
        assert_eq!((rows[0], rows[rows.len() - 1]), (MAP_TOP, MAP_BOTTOM - 1));
    }

    #[test]
    fn a_full_map_is_drawn_in_time() {
        // three parts full of streets of 20 to 40 px, which is what a town looks like
        let mut map = Map::new();
        map.take(&directions(Navigation::Underway));
        for index in 0..3 {
            let mut bytes = vec![0x80 * u8::from(index == 0) + 50];
            bytes.extend(
                (0..50).flat_map(|i: i32| {
                    [((i % 10) * 20 - 90) as i8 as u8, (30 - (i / 10) * 25 - i % 3 * 5) as i8 as u8]
                }),
            );
            map.take(&part(index, 3, &bytes));
        }
        let mut count = Count::default();
        draw(&mut count, &ready(), &map, CLOCK, false, false);
        // the SDK's guide: about 1.8 us a rectangle; the phone sends a map a second
        assert!(count.rects * 18 / 10 < 100_000, "{} rectangles", count.rects);
    }
}
