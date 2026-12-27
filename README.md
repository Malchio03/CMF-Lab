# CMF Lab

Independent apps for the CMF Watch Pro 2, with an Android companion to connect them to the phone.

> CMF Lab is a community project. It is not affiliated with, endorsed by or supported by Nothing Technology or CMF.
> Product names belong to their owners.

**Status: early development.** The music remote runs in a simulator on a computer. It has never been installed on a
watch, and the Android companion does not exist yet: a small script stands in for the phone.

| Part | What it is | State |
|---|---|---|
| `protocol/` | Specification of the watch-phone messages, with test vectors both sides must pass | Draft, version 1 |
| `watch/protocol/` | The protocol in Rust | Working, tested |
| `watch/music/` | Music remote: track, artist, play, pause, next, previous | Working in the simulator |
| `scripts/` | Simulator launcher and a stand-in for the phone | Working |
| Android companion | Bluetooth, media sessions, notifications, routing | Not started |
| Navigation, messaging, launcher | Further watch apps | Not started |

[docs/architecture.md](docs/architecture.md) explains how the parts fit together and why.

## Try it

You need macOS or Linux with Git, Python 3, a C compiler (`xcode-select --install` on a Mac) and
[Rust](https://rustup.rs). No watch is involved.

```bash
scripts/sim music --tcp 7070          # first terminal: opens the simulated watch
python3 scripts/fake_phone.py 7070    # second terminal: a phone with a made-up playlist
```

The first run downloads and builds the SDK's simulator. Click the buttons with the mouse. Stop the fake phone with
Ctrl+C and start it again to see how the app handles a lost connection. `scripts/sim music --help` lists the keys and
the options for scripted runs.

## Develop

Run these in `watch/`:

```bash
cargo test
cargo clippy --all-targets
cargo fmt --check
cargo build --release --package music --target thumbv7em-none-eabi    # the binary for the watch
```

That last command only builds the program. Packaging it and installing it on a watch are not set up here on purpose.

## Watch safety

Community apps need a modified firmware on the watch. Flashing it can go wrong, and this project has not verified a way
to recover a watch afterwards. Nothing in this repository writes to a watch.

## Built on

- [cmf-watch-sdk](https://github.com/fmctools/cmf-watch-sdk) (MIT), pinned to one commit in `watch/Cargo.toml`: the
  watch API, the UI toolkit and the simulator.

## License

Not chosen yet. Until a license file is added, all rights are reserved.
