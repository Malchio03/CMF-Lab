# Architecture

```mermaid
flowchart LR
    subgraph watch [Watch, Rust]
        run[run: the SDK's Api] --> app[app: screens, taps, storage]
        app --> screens[launcher, pairing, music, chats, keyboard, map, settings: drawing]
        screens --> paint[ui, paint, glyphs, words: shapes, letters, symbols, texts]
        app --> link[link: session, commands, timeouts]
        link --> codec[cmflab-protocol: encryption, messages]
    end
    subgraph phone [Phone]
        service[WatchService: thread, notification] --> transport[BleTransport: GATT]
        service --> core[core: session, messages]
        transport --> stub[core: the firmware's channel]
        fake[fake_phone.py, for tests]
    end
    run <-->|encrypted messages, 128 bytes at most| phone
    spec[protocol/: specification and vectors] -.-> codec
    spec -.-> fake
    spec -.-> core
```

## Decisions

### One watch app, not one per feature

The SDK gives each app its own storage and runs one app at a time. Separate apps for music, messages and maps would each
need their own pairing, 24 digits typed for each. One app shares the key and the connection. The cost is that everything
has to fit in one 128 KiB image; `scripts/package` watches that.

### Logic, drawing and hardware are separate

`app` and `link` decide, the screens draw, `run` talks to the SDK. Only `run` needs a watch or a simulator, so the rules
are covered by tests that finish in milliseconds. `link` never sends: it hands out the frame that is due and is told how
the SDK took it. Time is a parameter, so the tests cover hours in no time.

### A tap is decided by where the finger went down

The SDK documents that the position in `TOUCH_UP` is not reliable. A tap therefore counts for the button under
`TOUCH_DOWN`, unless the finger moves off it or the gesture turns into the back swipe.

### Letters and symbols are pictures

The SDK's font has hard edges and few letters. The design asks for smooth ones, so `scripts/make_glyphs.py` draws Inter
and the symbols of `watch/design/symbols.webp` with four strengths for each pixel, and `paint.rs` turns them into the
rectangles that the SDK offers. Equal rows are stored once, which suits letters: an upright stroke is one tall
rectangle. Together they take about 45 KB of the image, its largest part, so the large font has only the letters of
Italian and English; a title with others is shown in the small one. A font engine on the watch would need the outlines,
a rasteriser and memory for its results.

### Nine keys instead of a keyboard

A reply can be typed. Twenty-six keys on a round screen of 3 cm would each be 3 mm wide, a third of a fingertip, so the
keypad works like those of old phones: a key has three letters and their accents, and another tap within 0.9 s takes the
next one. It is slower than a prediction from single taps, which needs a dictionary that does not fit. The text stays on
the watch until the messenger has it: a reply that got lost can be sent again without typing it again.

### Music has a screen for each player

The user opens Spotify or Metrolist, not "music", and a command says which one it is for. Otherwise the watch could show
one player and stop the other. The watch counts the seconds of a track by itself; the phone reports a position only when
it jumps. The crown gives many clicks in a row, so the volume is sent once it rests, and the next one only after the
phone has answered: a phone may have no more than 7 steps, so the level it chose is where the next click starts.

What Android does not report, such as the volume of headphones that were just plugged in, comes with the answer to the
next PING. The same answer corrects a position that drifted because the speed is rounded.

### The specification comes before the code

The watch side is Rust and the phone side is Kotlin, so they cannot share an implementation. They share
`protocol/vectors.json` instead: the same bytes, tested on both sides. Generating both codecs from a schema (Protocol
Buffers, for example) would avoid writing them by hand, but it adds a dependency and a runtime to a program limited to
128 KiB, for a handful of messages. The vectors are written by a third implementation in Python, so that a
misunderstanding of the specification cannot hide in both the code and its expected results.

### Everything between watch and phone is encrypted by us

The SDK's own encryption uses a key that any Bluetooth client nearby can ask for. CMF Lab adds its own: a 24-digit code
typed once, HKDF-SHA256 for the keys, ChaCha20-Poly1305 for the messages, a growing counter against replays. The watch
has no random generator, which shapes the handshake; `protocol/README.md` explains how, and what is still exposed. The
primitives come from RustCrypto: writing them here would add risk and nothing else.

### The companion's core knows nothing about Android

`phone/core` takes bytes and returns bytes. Its tests run on the computer in a second, with the same vectors as the
watch. Android appears only in `phone/app`, which moves the bytes and shows the state. The firmware's own channel
protocol is there too, as a state machine (`StubHost`), because its corner cases (a full inbox, a closed app, a message
in flight when the link drops) are hard to provoke with real hardware.

### A foreground service with one thread

Android stops ordinary background work after a few minutes. A foreground service of the type `connectedDevice` is the
supported way to keep a Bluetooth connection, at the price of a permanent notification. Bluetooth callbacks, the session
and the timers all run on one thread, so there are no locks and no half-changed sessions. GATT operations wait in a
queue, because Android drops the second of two that overlap.

A watch with the manufacturer's firmware does not answer as the SDK's does. The companion then closes its connection and
does not try again until the user starts it: the link belongs to the manufacturer's app.

### A cover comes in small squares, when somebody looks at it

A swipe to the left on the music screen, or a tap on the title, shows the cover. The phone cuts it to a square, makes it
120 pixels wide and packs it into 7.2 KB, a quarter of the plain pixels. The watch asks for it three messages at a time and draws each part
as it comes. The rule that maps are never sent as images stays: a cover changes once in a song, a map every second.

The 7.2 KB are borrowed from the loader when the app starts, because the app's own 128 KiB are full. Without
that memory everything but the cover works. Players that give only an address for the picture have no cover: the phone does
not load anything for it.

### Music comes from media sessions, not from each player's own interface

Every Android player that shows controls on the lock screen publishes a `MediaSession`. Reading those covers Spotify,
Metrolist and all others with one piece of code, and needs no account, key or network. The price is the broad
"notification access" permission, which Android asks for before one app may see the sessions of another. The watch shows
the session of the player that the user opened. A command that the session does not offer, such as skipping an
advertisement, is answered with "unsupported" instead of being tried.

### Messages come from notifications

WhatsApp has no interface for other apps on the phone, and its web protocol is private. What Android supports is the
notification: `MessagingStyle` holds the last messages of a chat, and the reply button accepts a text through
`RemoteInput`, as a car or a watch would send it. The consequences are visible to the user: only chats that
had a notification while the companion ran appear, and "handed to the messenger" is all that CMF Lab knows about a reply.

The companion keeps those chats after they were read (`RecentChats`): 40 of them, 50 messages each, for 30 days. They are
in one file, encrypted with a key of the Android Keystore and excluded from backups, and turning the messages off or
taking back the access to notifications deletes it. A new notification is right about everything since its first message, so it replaces that part and is
added to what is older. The watch asks for one page at a time, because its incoming queue holds four messages.

The reply button of a read chat may still work, which is up to the messenger. It cannot be stored: after a restart a
chat without a notification can only be read, and the watch says so. Android can also give the same button to
another chat (`FLAG_UPDATE_CURRENT`); the old one would then answer there. The two are equal when that happens, and the
older chat loses its button.

A reply to the wrong person is the worst thing this app can do. A chat therefore has a number that never moves to
another one, a tap remembers the chat and not the row, and the reply carries the words that were on the screen. Showing
messages is off until the user turns it on, because the access to notifications may have been given for the music.

### Some emoji are letters

There are thousands of emoji, and the watch has room for about fifty: the common ones, in one colour, as letters of the
small font. The others are shown as a box, because a wrong face would say something else; for the same reason those that
lose their meaning at 18 pixels were left out. The room came from the smallest build (`opt-level = "z"`) and from
letters that share their rows. The keypad has a page of them, five on a key, and the quick replies end with four that one
tap sends; both use the same pictures. The phone adds U+FE0F to ❤, ✌ and ☀, which some apps would show in black and
white. Sending pictures from the phone would show all of them, but each would take a message of
its own, and four messages are all that the watch can queue.

### The phone speaks, not the watch

`VoiceGuide` in `core` decides when a turn is told: when it becomes the next one, some time before it, and when it is
there. The distances depend on how the user travels. `Voice` in the app puts that into words and gives them to the phone's
text-to-speech engine, which plays them on its speaker or the headphones and lowers the music meanwhile. During a call it
is silent. The engine is an app of its own, chosen in Android's settings, and it gets the names of the streets.

The watch has a speaker too, and the SDK can stream sound to it. That needs a steady stream over Bluetooth and code on the
watch, which has a few hundred bytes left.

### Google Maps comes first

A trip that the user starts in Google Maps appears on the watch by itself. The companion reads the notification that Maps
shows while it navigates, with the access that the user gave for music and messages: the turn, the distance, the street
and the time of arrival. "End" on the watch presses the button in that notification. Maps speaks for itself, so the
companion is silent. If the companion has a trip of its own at the same time, the watch shows the one from Maps.

`GoogleMaps` in `core` reads the texts. Their form is not documented and has changed before, so what it does not
recognise goes to the watch in the words of Maps, without an arrow: a wrong turn is worse than none. The turn is
recognised in English, as checked with the app; the Italian phrases are not confirmed. The notification has no
position and no route.

The map around the user is therefore the companion's own: position from Android, streets from OpenStreetMap. `NextStreet`
looks for the street that Maps names, also in its short form ("P.za" for "Piazza"), and marks the way to the turn and 80 m
into that street, but only if the distance and the direction of the turn agree with the map. If not, only the streets are
drawn. The whole route is not shown, because nobody knows it: routing to the same destination would need the destination,
which Maps does not tell, and could choose another way.

Such a trip begins while the companion is closed, and then Android gives the position only to an app that may have it "all
the time". Without that permission the watch shows the directions alone. The position is read only while Maps navigates;
the server with the streets learns the area.

The alternatives were reading the screen (the accessibility service sees everything the user does) and comparing the
picture of the arrow, which changes with every new design.

### A watch without CMF Lab gets notifications

A watch with the manufacturer's firmware cannot run CMF Lab, but it shows the phone's notifications, which the
manufacturer's app passes on. Maps' own is of little use there: it is permanent and changes every few seconds.
`TurnAlerts` in `core` picks out what matters: a turn is told when it becomes the next one and again 40, 120 or 400 m
before it, on foot, by bicycle or by car. `TurnNotifications` posts that in the words of Maps, silently, because Maps
speaks on the phone. Each one is new and not a change of the last, and takes its place.

This part belongs to `NotificationAccess`, which Android itself keeps running, and not to `WatchService`: it needs no
pairing and no connection. It is off until the user turns it on. Whether a watch shows it, and how late, is up to the
manufacturer's app.

### The map is made of lines

An image of the screen has 434 KB, about 3,500 messages, and would need a new one at every step. A map for the watch is
at most 300 bytes: up to 150 points, relative to the user and already turned to where they go. The phone cuts the
streets to the screen, drops points that nobody would see (Douglas-Peucker) and sends the route first and then the
nearest and most important streets, until three messages are full. The watch only connects points, once a second. The
price is a map without names and buildings, which at arm's length nobody misses.

### Who finds the way

`phone/core` follows the route: position, next turn, distance, whether the user has left it. Three bad positions in a
row count as off the route, one does not, and an inexact position counts for nothing. Search, route and streets come
from OpenStreetMap data through Nominatim, OSRM and Overpass. The default servers belong to the community, need no
account or key, and allow light personal use: at most one request a second, a name in the User-Agent, attribution. The
companion asks for a route at most every 20 seconds and for streets every 30, and only outside the area it already has.
**An app with many users must not use these servers**; the addresses can be changed in the companion for that reason.
The alternatives were a commercial service (a key that has to be kept secret, and an account) and routing on the phone
(hundreds of megabytes of map to download and a large native library).

The servers learn what the user searches for, where they are and where they go. The companion says so before the first
search. The position is read only during a trip, and neither it nor the destination is stored or logged.

The service declares the type `location` only during a trip and only when the user starts one with the companion on the
screen. That is why these trips need no permission for the position "all the time".

### Commands run at most once

The transport can lose a message, deliver it late, or leave the sender without an answer. Two choices are possible:
retry and risk running a command twice, or never retry and risk not running it. A lost "next" costs the user one more
tap; a doubled one skips a track they wanted. CMF Lab never retries, and reads the player's real state after every
reconnection. `protocol/README.md` has the full rules.

### The state is not on the stack

The loader gives an app 8 KiB of stack without a guard, so an overflow changes other memory and shows up later as
something else. The state of the app takes about 3 KiB, and building it on the stack took copies of it as well: the
deepest chain of calls needed 7.2 KB. It is therefore a static, built by the compiler, and the chain needs 4.2 KB; that
costs 2 KB of the image. `scripts/check-stack` adds up the frames along that chain, which is the handshake.

### The phone does the heavy work

A watch app gets 128 KiB for code and data, an 8 KiB stack and 128-byte messages, and it runs only while it is on the
screen. Media sessions, notifications, map data and routing belong to the phone, which sends the watch what it needs to
draw.

### What stays out of this repository

- Firmware images, and tools that write to a watch.
- Code from `cmf-watch-utils`, which is AGPL-3.0: it may be used as a separate tool, not copied.
- Code from other community apps. CMF Lab depends on the SDK and writes its own applications.
