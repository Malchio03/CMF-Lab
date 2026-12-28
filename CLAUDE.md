# CMF Lab: notes for the next session

Read `README.md`, `docs/architecture.md` and `protocol/README.md` first. This file holds only state and decisions.

## Rules from the owner

- Talk to the owner in Italian. Code, comments, commits and documentation in the repository are in English.
- The owner's watch runs the SDK's firmware `stub-v19` since 2026-12-28 21:27. The owner first decided not to risk it, then said
  yes to that one step after the risks were told. The loader (2026-12-19) and CMF Lab followed the same day, and the phone is paired. Every further step that writes to the
  watch (loader, app, another firmware, back to stock) needs its own explicit yes. The owner runs these steps in the Mac's
  Terminal (`~/cmf-emulator/orologio.sh`): macOS keeps Bluetooth from the Claude app.
- Ask before destructive operations, force pushes, releases or changes of visibility. The repository is public since 2026-12-28, at
  the owner's word: everything pushed can be read by anybody.
- No code from CMFX, other community apps or `cmf-watch-utils` (AGPL-3.0). No keys, personal data or firmware.
- Never say that something works without having checked it. Report passed, failed and not run separately.
- Each stage ends with: tests, commit and push, an Italian PDF in `~/Desktop/CMF-Lab-guide` (outside the repository),
  this file updated, a short summary.

## Stages

| | Stage | State |
|---|---|---|
| 1 | Encrypted protocol, command tracker, vectors | Done |
| 2 | Watch app: launcher, pairing, music, settings | Done |
| 3 | Android companion: core, BLE, background service | Done, BLE with the community firmware run between two emulators only |
| 4 | Music: MediaSession | Done, the owner says it works on the phone |
| 5 | WhatsApp: notifications and quick replies | Done, the owner says it works on the phone |
| 6 | Navigation: OpenStreetMap, route, GPS, directions | Done, tried with an emulated GPS and the real servers |
| | Emoji to send, spoken directions | Done, not tried on the phone |
| | Google Maps' own trips on the watch, with the streets | Done, the owner says it works on the phone |
| | Turns of Google Maps as notifications, for the stock watch | Done, the example reaches the owner's watch; not tried on a trip |
| | New look from the owner's drawings, a keypad for replies, volume, "end the trip" | Done |
| 7 | End-to-end tests, GitHub Actions, documentation, license proposal | Done |

## Paused

The owner paused the work on the code on 2026-12-28, to study it. Nothing is half done: `main` holds everything and its CI passed. Do
not start new work unasked. What stays in use is the companion with "Turns as notifications".
The study book is `~/Desktop/CMF-Lab-guide/CMF-Lab-libro.pdf`: guide 0 (theory) and the guides 1 to 15 in one file, built with
`sorgenti/build.py --book`. To resume, begin with step 0.

## Next steps

0. The owner tries the turns as notifications on the stock watch (`15-svolte-come-notifiche.pdf`). On 2026-12-28 Nothing X
   passed the example on and the watch shook. Open: a real trip in Google Maps, how late the notifications come, and
   whether the second one of a turn shows up. Wait for the results.
1. Try the companion on a real phone: Spotify, Metrolist, WhatsApp, GPS, the start after a reboot. No watch is needed.
   The owner does it with the list in `~/Desktop/CMF-Lab-guide/9-prova-sul-telefono.pdf`; wait for the results.
   Reported as fine on 2026-12-28 (Nothing A069P, Android 17): pairing, music, WhatsApp before the recent chats. Open:
   recent chats (`10-chat-recenti.pdf`), navigation, endurance.
2. The watch itself, if and when the owner decides: BLE, the flicker of the map, what the loader's functions need of the
   stack. None of it can be answered by the simulator.
3. Only if the owner changes the decision above. To install: the watch needs the patched firmware of the SDK (stock 1.0.0.73, `docs/ota.md` there), then the loader, then
   `watch/target/cmflab.wp2app` (`scripts/package`). The package passed `scripts/e2e-firmware` on the emulated firmware on
   2026-12-28 (`docs/firmware-emulator.md`, set up in `~/cmf-emulator`). `--android` does the same with the
   companion's `BleTransport`, also passed. The update to the SDK's firmware, an
   interrupted one and the way back to stock passed there too, but with the emulator's model of the bootloader. Not known: which
   way the real crown turns the volume. The owner's watch is a Watch Pro 2 that had the stock 1.0.0.73 (read from it on 2026-12-28).
   The steps are in `14-orologio-vero.pdf`, the files and a script that asks before each write in `~/cmf-emulator`
   (`public/files`, `orologio.sh`). They use the SDK's firmware `stub-v32` and the loader of 2026-12-24, built from source;
   `e2e-firmware` passed on them with both phones. No step was run on the watch.
   No way back is proven for a real watch whose firmware crashes at the start (researched on 2026-12-28): the screen "Please
   connect to the app to upgrade again" belongs to the main program, crown + charger is unconfirmed, and the chip's USB
   mode (ADFU) was never shown on this model. An update that only broke off has been repaired by others.
   Stress on 2026-12-28, in the emulator only, asked for by the owner: `stub-v32` passed 30 starts, 24 starts after 48 power cuts,
   changes of battery and charger, cuts while installing the loader and the app, and while the app was open. The update passed cuts
   at 5 to 99 %. The stock firmware behaved the same. Script and logs: `~/cmf-emulator/public/stress.py`, `stress-2026-12-28`.
   It proves little about a watch: the SDK says of `stub-v32` "tested in the emulator only, not on a watch" (its PR 99), and two
   other builds failed on the author's watch first, while the emulator showed the cause only afterwards (its PRs 70 and 124). The bootloader's last
   write was not tested, because the emulator has no real bootloader. Decide on a version that ran on a Watch Pro 2 first.
   `stub-v19` on 2026-12-28: somebody updated a real Watch Pro 2 from `stub-v11` to it and it started (comment on the SDK's PR 75);
   nobody is known to have gone there straight from stock. Built from its tag, because it is no longer published (48 is, marked
   "emulator"). In the emulator it passed what `stub-v32` did: the update from stock with cuts at 5 to 99 %, 30 starts, 24 starts
   after 48 cuts, battery, cuts while installing and in the app, `e2e-firmware` with both phones, and the way back to stock. It has
   no crash guard (that came with 28): a CPU fault in an app restarts the watch. Files in `~/cmf-emulator/v19/files`, used by
   `orologio.sh`; `orologio-32.sh` is the old one. On 2026-12-28 it went onto the owner's watch straight from stock: 1.65 MB in 80 s, accepted (`0xa041 01`), restarted by itself.
   The owner reports the version ends in `-fmc` and touch and crown work. Then the loader and CMF Lab went on, the phone was
   paired over Bluetooth, and the owner says "everything works", without details. So ask before calling one of these done: the
   flicker of the map, the direction of the crown for the volume, replies to read chats, next to Nothing X, battery, a day of use.
4. Before anybody else gets the apps: the rules for the logos, and the notices of the libraries that are built in.

## Decisions that are easy to forget

- The watch has no random source. `epoch` must be stored before the first HELLO, or old sessions could be replayed.
- 2 of the 24 digits are check digits, so the code carries 73 bits.
- A message has 104 bytes after encryption. Title and artist went from 64/48 to 56/37 for that, and for the
  position and the volume.
- `scripts/make_vectors.py` writes `protocol/vectors.json`. Never edit the JSON by hand or generate it from Rust or
  Kotlin.
- `cmf-watch-workbench` is at `ConnorSawaya/cmf-watch-workbench` (MIT), not under fmctools. It builds on the same SDK, and
  nothing in this project relies on it.
- Never use the position in `TOUCH_UP`: the SDK says it is unreliable on the watch, while the simulator hides that.
- The icon comes from `scripts/make_icon.py`; `watch/.cargo/config.toml` tells the SDK's macro where it is.
- The stack on the watch is 8 KiB and nothing guards it. The app's state is a static for that reason (with it on
  the stack the deepest chain of calls took 7.2 KB, now 4.2). `scripts/check-stack` measures that chain and
  fails above 5 KiB; on the emulated firmware 4.3 KB were used in all, with the loader's functions.
- The image is at its limit: 223 bytes are left (2026-12-28). The cover and the wave fit because HKDF is written out in `handshake.rs`
  instead of a library, and because texts are searched as bytes, without the library's Unicode code. `opt-level = "z"` and the shared rows of the letters are
  already used. If something has to go: the emoji take 6 KB, the letters outside Latin-1 in the small font about 5 KB.
- `BleTransport` runs in `scripts/e2e-firmware <folder> --android <port>`. Elsewhere the emulator talks to the simulator through
  `SimulatorTransport` (debug builds only, watch address `sim:10.0.2.2:port`). On a phone the same class works through
  `adb reverse`, and the debug build lists that simulator among the watches.
- What stops after `onDestroy` on the service's thread must not use the service as context for a receiver: Android has removed it
  by then.
- Compose BOM 2026.09.00 is the newest that compiles with platform 37.0; later ones want 37.1.
- The newest HELLO is stored per pairing `generation`, so a service that is stopping cannot spoil a new pairing.
- The state of a screen never takes more than 4 messages: the SDK's incoming queue holds 4.
- Chats stay after they were read (`RecentChats`), for 30 days and encrypted on disk (`ChatFile`): the owner chose that on
  2026-12-28, after "only in memory" at first. What is too old leaves the file when the service writes it, not by a
  timer. The whole WhatsApp history is out of reach with supported interfaces. Whether WhatsApp accepts a reply to a read chat has
  to be tried on the phone; it could also swallow one without an error, and the watch would say "handed over".
- The title of a WhatsApp notification names who wrote last, also "You": never use it as the name of a chat. The name
  comes from the conversation's shortcut, then from the other person (seen on the owner's phone on 2026-12-28).
- The owner would like the whole list of chats, as in WhatsApp. No supported interface has it: the shortcuts are for the
  default launcher only, and linking an unofficial client breaks WhatsApp's terms. Told on 2026-12-28.
- SYNC for chats has a page. This changed messages without a new protocol version, because nobody else has the apps: the
  companion and the watch app must come from the same commit.
- `TextPages` (phone) assumes 9 lines of 19 characters on the watch; a test in `chats.rs` checks it with the real font.
- Debug builds also treat their own notifications as a messenger's, for `MessagesTest`.
- The cover (2026-12-28, asked for by the owner) needs 7.2 KB from the loader's memory service; the simulator has none and uses a
  static. A swipe to the right is the watch's own "back", so only the one to the left is free. The simulator handles messages every
  250 ms, so a cover takes 6 s there; on the emulated firmware 19 it took 2.3 s. The owner says that it works on the real watch and phone
  (2026-12-28, without details). The phone's app and the watch app must again come from the same commit.
- The map redraws the whole screen once a second into the SDK's single buffer. Whether that flickers can only be seen on
  a watch; the SDK's "direct display" has a second buffer.
- Directions are spoken by the phone (`VoiceGuide`, `Voice`), on by default. The owner asked for it on 2026-12-28, "as on
  the Apple Watch". The watch's speaker was left out: no room for the code. In a car the last call comes 60 m before the turn,
  which is short on a motorway.
- A trip started in Google Maps is shown through its notification (`GoogleMaps` in `GuidanceFeature.kt`, `OtherNavigation`). The
  owner asked for it on 2026-12-28, so as not to depend on the companion for maps. Tried in the emulator with the real app,
  26.50.01 (the owner's version, English), on a made-up walk; "End" on the watch ended it there. The Italian phrases are a
  guess. Unknown words get no arrow. Tests for the phone: `12-google-maps.pdf`.
- The owner wanted to see the road too (2026-12-28), and Maps does not give its route. `NextStreet` marks only the next turn, if name,
  distance and direction agree with OpenStreetMap; needs "Allow all the time" for the position. Tried with the recorded words
  of Maps on the real streets of Milan; on 2026-12-28 the owner reported that it works on the phone, without details (walking to
  a turn, car and bike not confirmed). The 26.14 form has no metres left, so it gets no map.
- `TurnNotifications` runs in `NotificationAccess`, without `WatchService`, which needs a pairing. It must not use
  `CATEGORY_NAVIGATION`: debug builds read their own notifications of that kind as Maps' (`navigators`), in a circle.
- `BleTransport` leaves a watch with the stock firmware at once and does not try again until a new start (2026-12-28). A failed
  discovery of the services is another case: it says nothing about the firmware and is tried again.
- `scripts/e2e-android` decrypts what the phone says and checks its order, because the watch gives nothing back for a
  map.
- In tests use 127.0.0.1: Android's default loopback address is IPv6.
- A `User-Agent` for the map servers names the app and nobody personally. Logs never contain an address of a request.
- `watch/app/src/glyphs.rs` is generated: `python3 scripts/make_glyphs.py <folder with Inter>`. The symbols come from
  the owner's sheet, `watch/design/symbols.webp`; those it does not have (slight and sharp turns, roundabout, gear, the
  user on the map) are drawn in the script. 51 emoji come from Noto Color Emoji through `watch/design/emoji.html` and
  `emoji.png` (Apple's may not be passed on). Other emoji, and letters that the fonts lack, are shown as a box and never
  as "?", which would turn a statement into a question. Similar ones share a picture: hearts, 😀😃😁.
- One volume command at a time: the next level counts from what the phone made of the last one, because phones have as
  few as 7 steps. What was turned before the app was hidden or the screen opened is dropped.
- The answer to PING is the present state if the watch shows an old one. It corrects what Android does not report.
- Orange means "press here", yellow is a warning. All texts are in `words.rs`.
- The symbols for WhatsApp and Spotify are trademarks: check their rules before giving the app to anybody.
- The simulator refuses to hide the loader's clock (-95), so its screenshots show it above the header. The app draws its
  own time only when the loader agreed.
- `com.metrolist.music` as Metrolist's package name comes from APKMirror and IzzyOnDroid (checked on 2026-12-28).
- `scripts/make_screenshots.py` makes the pictures of the README, with made-up chats. Never put real ones there.
- `scripts/e2e` and `scripts/e2e-android` with `SHOTS=folder` keep the watch's screenshots.
- The license is Apache-2.0, chosen by the owner on 2026-12-28. `LICENSE` is the unchanged text of apache.org; what is
  special to this project goes in `NOTICE`.
- Commits alternate the `Co-Authored-By` line between the owner (name and noreply address from the local Git
  configuration) and Claude. The owner asked for it.
- The computer has 8 GB: run `./gradlew --stop` before using the emulator, and start it with `-read-only` so that the
  owner's virtual device does not change.

## Commands

GitHub runs all but the last two after every push to `main` (`.github/workflows/ci.yml`).

```bash
(cd watch && cargo test && cargo clippy --all-targets && cargo fmt --check)
python3 scripts/make_vectors.py --check      # needs the `cryptography` package
scripts/e2e && scripts/package && scripts/check-stack
(cd phone && ./gradlew :core:test :app:lintDebug :app:assembleDebug :app:assembleDebugAndroidTest)
scripts/e2e-android [NavigationTest ...]     # with an emulator running
scripts/e2e-firmware ~/cmf-emulator          # the package on the real firmware, see docs/firmware-emulator.md
```
