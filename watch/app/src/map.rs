//! The map: the next turn, and the lines the phone drew around the user.

use crate::launcher::heading;
use crate::link::{Link, Status};
use crate::ui::{ACCENT, BACKGROUND, MUTED, TEXT, WARNING, clear, line};
use cmf_wp2_ui::{C, Rgb, SIZE, Surface, draw as shape, font, text};
use cmflab_protocol::{Directions, LINES_MAX, Lines, MAP_PARTS_MAX, Message, Navigation, STREET_MAX, Text, Turn};

/// What the phone told about the trip.
pub struct Map {
    /// None until the phone has answered.
    state: Option<Navigation>,
    turn: Turn,
    distance: u16,
    remaining: u32,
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
            remaining: 0,
            minutes: 0,
            street: Text::new(),
            shown: Sketch::EMPTY,
            coming: Sketch::EMPTY,
            next_part: 0,
        }
    }

    #[cfg(test)]
    pub(crate) fn is_known(&self) -> bool {
        self.state.is_some()
    }

    /// Whether the screen looks different now.
    pub fn take(&mut self, message: &Message) -> bool {
        match *message {
            Message::Directions(Directions { state, turn, distance, remaining, minutes, street }) => {
                (self.state, self.turn, self.distance) = (Some(state), turn, distance);
                (self.remaining, self.minutes) = (remaining, minutes);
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
const USER_Y: i32 = 318;
const MAP_TOP: i32 = 116;
const MAP_BOTTOM: i32 = 398;
/// Pixels in a unit of the map.
const UNIT: i32 = 2;

const STREET: Rgb = Rgb(0x5A, 0x64, 0x60);
const STREET_W: i32 = 3;
const ROUTE_W: i32 = 9;

pub fn draw(s: &mut impl Surface, link: &Link, map: &Map) {
    clear(s);
    let state = map.state.filter(|_| link.status() == Status::Ready);
    if let Some(Navigation::Underway | Navigation::OffRoute) = state {
        draw_lines(s, map.shown.lines());
        // lines are wider than the points between which they run
        s.rect(0, 0, SIZE, MAP_TOP, BACKGROUND.rgb565());
        s.rect(0, MAP_BOTTOM, SIZE, SIZE - MAP_BOTTOM, BACKGROUND.rgb565());
    }
    let name = map.street.as_str();
    match state {
        None => heading(s, link, "Map"),
        Some(Navigation::Idle) => {
            heading(s, link, "Map");
            words(s, ["Choose a destination", "in CMF Lab on the phone"], TEXT);
            line(s, 380, "Map data: OpenStreetMap", 300, MUTED);
        }
        Some(Navigation::Searching) => {
            heading(s, link, "Map");
            words(s, ["Finding the way to", name], TEXT);
        }
        Some(Navigation::Failed) => {
            heading(s, link, "Map");
            words(s, ["No way found to", name], WARNING);
            line(s, 300, "Trying again soon", 300, MUTED);
        }
        Some(Navigation::Arrived) => {
            draw_turn(s, C, 150, Turn::Arrive);
            words(s, ["You have arrived", name], ACCENT);
        }
        Some(Navigation::Underway) => {
            draw_turn(s, C - 120, 78, map.turn);
            text::big(s, C - 80, 44, metres(map.distance.into()).as_str(), 4, TEXT.rgb565());
            font::fitted(s, C - 80, 86, name, 232, ACCENT.rgb565());
            draw_rest(s, map);
        }
        Some(Navigation::OffRoute) => {
            line(s, 52, "Off the route", 240, WARNING);
            line(s, 82, "Looking for another way", 300, MUTED);
            draw_rest(s, map);
        }
    }
}

fn words(s: &mut impl Surface, lines: [&str; 2], colour: Rgb) {
    line(s, 206, lines[0], 380, colour);
    line(s, 238, lines[1], 380, TEXT);
}

/// What is left of the way.
fn draw_rest(s: &mut impl Surface, map: &Map) {
    let mut rest = metres(map.remaining);
    rest.push("  ");
    if map.minutes >= 60 {
        number(&mut rest, (map.minutes / 60).into());
        rest.push(" h ");
    }
    number(&mut rest, (map.minutes % 60).into());
    rest.push(" min");
    line(s, 408, rest.as_str(), 236, TEXT);
}

fn draw_lines(s: &mut impl Surface, lines: Lines) {
    // the phone puts the route first, so that it always fits; here it has to lie on top
    for route in [false, true] {
        for (_, points) in lines.iter().filter(|line| line.0 == route) {
            let mut before = None;
            for (x, y) in points {
                let (x, y) = (C + UNIT * i32::from(x), USER_Y + UNIT * i32::from(y));
                let (w, colour) = if route { (ROUTE_W, ACCENT) } else { (STREET_W, STREET) };
                if let Some((x0, y0)) = before {
                    shape::line(s, x0, y0, x, y, w, colour, BACKGROUND);
                    if route {
                        shape::disc(s, x0, y0, ROUTE_W / 2, colour, colour); // closes the gap in the bend
                    }
                }
                before = Some((x, y));
            }
        }
    }
    shape::disc(s, C, USER_Y, 13, BACKGROUND, BACKGROUND);
    shape::disc(s, C, USER_Y, 10, TEXT, BACKGROUND);
}

/// Eighths of a turn, clockwise from straight up, in percent.
const WAYS: [(i32, i32); 8] = [(0, -100), (71, -71), (100, 0), (71, 71), (0, 100), (-71, 71), (-100, 0), (-71, -71)];

/// The sign for a turn, 52 px wide and high.
fn draw_turn(s: &mut impl Surface, x: i32, y: i32, turn: Turn) {
    let way = match turn {
        Turn::Arrive => {
            shape::ring(s, x, y, 15, 22, ACCENT, BACKGROUND);
            shape::disc(s, x, y, 7, ACCENT, BACKGROUND);
            return;
        }
        Turn::Roundabout => {
            arrow(s, (x, y + 24), 0, 46);
            shape::ring(s, x, y + 2, 9, 16, TEXT, BACKGROUND);
            return;
        }
        Turn::UTurn => {
            stroke(s, (x + 13, y + 22), (x + 13, y - 16));
            stroke(s, (x + 13, y - 16), (x - 11, y - 16));
            arrow(s, (x - 11, y - 16), 4, 32);
            return;
        }
        Turn::Straight => {
            arrow(s, (x, y + 22), 0, 44);
            return;
        }
        Turn::SlightRight => 1,
        Turn::Right => 2,
        Turn::SharpRight => 3,
        Turn::SharpLeft => 5,
        Turn::Left => 6,
        Turn::SlightLeft => 7,
    };
    stroke(s, (x, y + 22), (x, y));
    arrow(s, (x, y), way, 24);
}

/// A thick line with round ends.
fn stroke(s: &mut impl Surface, from: (i32, i32), to: (i32, i32)) {
    const W: i32 = 7;
    shape::line(s, from.0, from.1, to.0, to.1, W, TEXT, BACKGROUND);
    for (x, y) in [from, to] {
        shape::disc(s, x, y, W / 2, TEXT, TEXT);
    }
}

fn arrow(s: &mut impl Surface, from: (i32, i32), way: usize, length: i32) {
    let step = |(x, y): (i32, i32), way: usize, length: i32| {
        let (dx, dy) = WAYS[way % WAYS.len()];
        (x + dx * length / 100, y + dy * length / 100)
    };
    let tip = step(from, way, length);
    stroke(s, from, tip);
    for side in [way + 3, way + 5] {
        stroke(s, tip, step(tip, side, 14));
    }
}

/// A distance as the user needs it: nobody walks 123 m to the metre.
fn metres(value: u32) -> Text<24> {
    let mut text = Text::new();
    match value {
        0..1000 => {
            number(&mut text, (value + 5) / 10 * 10);
            text.push(" m");
        }
        1000..10_000 => {
            number(&mut text, value / 1000);
            text.push(".");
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

fn number(text: &mut Text<24>, value: u32) {
    if value >= 10 {
        number(text, value / 10);
    }
    let digit = [b'0' + (value % 10) as u8];
    text.push(core::str::from_utf8(&digit).unwrap_or_default());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::tests::ready;
    use crate::ui::tests::assert_on_the_panel;
    use cmf_wp2_ui::{Count, Fb};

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
            (1000, "1.0 km"),
            (9999, "9.9 km"),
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
            assert_on_the_panel(|s| draw(s, &link, &map));
        }
        assert_on_the_panel(|s| draw(s, &link, &Map::new()));
        assert_on_the_panel(|s| draw(s, &Link::new(), &Map::new()));
    }

    #[test]
    fn lines_stay_between_the_words() {
        let mut map = Map::new();
        map.take(&directions(Navigation::Underway));
        let picture = |map: &Map| {
            let mut pixels = vec![0u16; (SIZE * SIZE) as usize];
            draw(&mut Fb::new(&mut pixels), &ready(), map);
            pixels
        };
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
        draw(&mut count, &ready(), &map);
        // the SDK's guide: about 1.8 us a rectangle; the phone sends a map a second
        assert!(count.rects * 18 / 10 < 100_000, "{} rectangles", count.rects);
    }
}
