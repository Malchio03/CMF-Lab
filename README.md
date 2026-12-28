# CMF Lab

Maps, messages and music on the CMF Watch Pro 2: an app for the watch in Rust, and an Android companion in Kotlin that connects
it to the phone.

| <img src="docs/images/home.png" width="200" alt="The four symbols of the launcher"> | <img src="docs/images/chats.png" width="200" alt="A list of chats"> | <img src="docs/images/chat.png" width="200" alt="An open chat"> | <img src="docs/images/keypad.png" width="200" alt="A reply on the keypad"> |
|:---:|:---:|:---:|:---:|
| Launcher | Recent chats | A chat | Typing a reply |
| <img src="docs/images/replies.png" width="200" alt="Ready-made replies and four emoji"> | <img src="docs/images/map.png" width="200" alt="A map with the next turn"> | <img src="docs/images/music.png" width="200" alt="A track with a wave as its progress"> | <img src="docs/images/cover.png" width="200" alt="The cover of the track"> |
| Quick replies | The next turn | Music and volume | A swipe shows the cover |

The pictures come from the simulator, with made-up people and music (`scripts/make_screenshots.py`). The watch speaks Italian; its
texts are all in [words.rs](watch/app/src/words.rs).

## What it does

- **Messages**: reads WhatsApp chats that arrived as notifications, and answers with a keypad, ready-made replies or emoji.
- **Maps**: shows the turns of a trip started in Google Maps, with the streets around the next one. The companion can also plan its own
  route with OpenStreetMap and speak the directions.
- **Music**: controls Spotify and Metrolist, with progress, volume and cover.
- **Privacy**: all traffic between watch and phone is encrypted (ChaCha20-Poly1305), after pairing with a code of 24 digits.
- **Small**: the whole watch app fits into 128 KiB, with 8 KiB of stack.

> CMF Lab is a community project. It is not affiliated with, endorsed by or supported by Nothing Technology or CMF.
> Product names belong to their owners.

**Status: everything planned is built, and since 2026-12-28 it runs on one real watch and phone.** That is a CMF Watch Pro 2
with the SDK's modified firmware (`stub-v19`), and a Nothing phone. How it does over days, and its battery, are not known yet.
The app needs that firmware, and no way back is proven for a watch that does not start after the update: do not try it on a
watch you cannot lose. The automatic tests use a simulator, and the firmware in an emulator
([docs/firmware-emulator.md](docs/firmware-emulator.md)).
With a watch as it was bought, the turns of Google Maps work as notifications.

| Part | What it is | State |
|---|---|---|
| `protocol/` | Specification of the encrypted watch-phone protocol, with test vectors every side must pass | Draft, version 2 |
| `watch/protocol/` | The protocol in Rust | Tested |
| `watch/app/` | The watch app: launcher, pairing, music with volume and covers, messages with a keypad, map, settings | Tested in the simulator |
| `watch/design/` | The sheet of symbols that the watch app is drawn from, and its icon | |
| `scripts/` | Simulator launcher, protocol in Python, a stand-in for the phone, the generators of letters, symbols and screenshots | Working |
| `tests/` | End-to-end tests: the real watch app against the stand-in | Working |
| `phone/core/` | The phone's side in Kotlin, without Android: encrypted session, the firmware's channel protocol, routes and map drawing | Tested |
| `phone/app/` | Android companion: pairing, background service, music and covers, WhatsApp messages, navigation, turns of Google Maps as notifications, Bluetooth | Tested in the emulator, Bluetooth with the emulated watch |

[docs/architecture.md](docs/architecture.md) explains how the parts fit together and why.

## Try it

You need macOS or Linux with Git, Python 3.10 or later with the `cryptography` package, a C compiler
(`xcode-select --install` on a Mac) and [Rust](https://rustup.rs). No watch is involved.

```bash
scripts/sim cmflab --tcp 7070         # first terminal: opens the simulated watch
python3 scripts/fake_phone.py 7070    # second terminal: a phone with a made-up playlist
```

The first run downloads and builds the SDK's simulator. The fake phone prints a pairing code: click any symbol on the
watch and type it with the mouse. The mouse wheel is the crown. Stop the fake phone with Ctrl+C and start it again to
see how the app handles a lost connection. `scripts/sim cmflab --help` lists the keys and the options for scripted runs.

The companion can be tried on a real phone without a watch. Its debug build offers "Simulator (USB, port 7070)" as a
watch; the cable takes the place of Bluetooth:

```bash
adb install -r phone/app/build/outputs/apk/debug/app-debug.apk    # built as described below
adb reverse tcp:7070 tcp:7070                                     # again after the cable was unplugged
scripts/sim cmflab --tcp 7070
```

A watch with the manufacturer's firmware can show the turns of Google Maps too, as notifications: turn on "Turns as
notifications" in the companion, and let the watch's own app pass on the notifications of CMF Lab. That needs no
pairing with CMF Lab. "Send an example" shows whether they arrive.

## Develop

```bash
(cd watch && cargo test && cargo clippy --all-targets && cargo fmt --check)
python3 scripts/make_vectors.py --check    # the test vectors match the specification's third implementation
scripts/e2e                                # end-to-end tests in the simulator
scripts/package                            # builds the package for a watch and checks the 128 KiB limit
scripts/check-stack                        # and how much of the 8 KiB of stack it can need
```

The companion needs a JDK 17 or later and an Android SDK with platform 37 (`ANDROID_HOME`, or `sdk.dir` in
`phone/local.properties`):

```bash
cd phone
./gradlew :core:test :app:lintDebug
./gradlew :app:assembleDebug :app:assembleDebugAndroidTest
../scripts/e2e-android    # with a running emulator: the real service and the real watch app, together
```

`package` only writes the file `watch/target/cmflab.wp2app`. Installing it on a watch is not set up here on purpose.

GitHub Actions runs all of this after every push, except `scripts/e2e-android`: an emulator would use up most of the free
minutes of a private repository.

## Watch safety

Community apps need a modified firmware on the watch. Flashing it can go wrong, and this project has not verified a way
to recover a watch afterwards. Nothing in this repository writes to a watch.

## How it was made

Malchio03 set the goals, decided on the design and the risks, and tried it on the watch and the phone. The code was written with
Claude in Claude Code; the commits name it as a co-author. The reverse engineering of the watch's firmware is the work of the
community behind the SDK below, not of this project.

## Built on

- [cmf-watch-sdk](https://github.com/fmctools/cmf-watch-sdk) (MIT), pinned to one commit in `watch/Cargo.toml`: the
  watch API, the UI toolkit and the simulator.
- Map data © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), ODbL, fetched while you navigate and
  never stored here. The companion's default servers (Nominatim, FOSSGIS routing, Overpass) are run by the community for
  light use; see [docs/architecture.md](docs/architecture.md) before giving the app to others.
- [Inter](https://rsms.me/inter/) by The Inter Project Authors, SIL Open Font License 1.1
  ([LICENSES/Inter-OFL.txt](LICENSES/Inter-OFL.txt)): the letters on the watch are pictures of it, made by
  `scripts/make_glyphs.py`.

The symbols for WhatsApp, Spotify, Metrolist and Maps say which app a screen controls. WhatsApp and Spotify are
trademarks of their owners, whose rules for logos have to be checked before this app is given to others.

## License

[Apache License 2.0](LICENSE), copyright 2026 Malchio03. [NOTICE](NOTICE) has to go along with every copy.

The license covers the code and the documentation of this project. It does not cover the names and symbols of other
products (section 6 of the license), and Inter keeps its own.
