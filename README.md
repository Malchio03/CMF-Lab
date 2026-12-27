# CMF Lab

Independent apps for the CMF Watch Pro 2, with an Android companion to connect them to the phone.

> CMF Lab is a community project. It is not affiliated with, endorsed by or supported by Nothing Technology or CMF.
> Product names belong to their owners.

**Status: early development.** The watch app runs in a simulator on a computer. It has never been installed on a watch,
and the Android companion does not exist yet: a small script stands in for the phone.

| Part | What it is | State |
|---|---|---|
| `protocol/` | Specification of the encrypted watch-phone protocol, with test vectors every side must pass | Draft, version 2 |
| `watch/protocol/` | The protocol in Rust | Tested |
| `watch/app/` | The watch app: launcher, pairing, music, settings | Tested in the simulator |
| `scripts/` | Simulator launcher, protocol in Python, a stand-in for the phone | Working |
| `tests/` | End-to-end tests: the real watch app against the stand-in | Working |
| Android companion | Bluetooth, media sessions, notifications, routing | Not started |
| Messages, map | Further screens of the watch app | Not started |

[docs/architecture.md](docs/architecture.md) explains how the parts fit together and why.

## Try it

You need macOS or Linux with Git, Python 3.10 or later with the `cryptography` package, a C compiler
(`xcode-select --install` on a Mac) and [Rust](https://rustup.rs). No watch is involved.

```bash
scripts/sim cmflab --tcp 7070         # first terminal: opens the simulated watch
python3 scripts/fake_phone.py 7070    # second terminal: a phone with a made-up playlist
```

The first run downloads and builds the SDK's simulator. The fake phone prints a pairing code: click Music on the watch
and type it with the mouse. Stop the fake phone with Ctrl+C and start it again to see how the app handles a lost
connection. `scripts/sim cmflab --help` lists the keys and the options for scripted runs.

## Develop

```bash
(cd watch && cargo test && cargo clippy --all-targets && cargo fmt --check)
python3 scripts/make_vectors.py --check    # the test vectors match the specification's third implementation
scripts/e2e                                # end-to-end tests in the simulator
scripts/check-size                         # builds for the watch and checks the 128 KiB limit
```

`check-size` only builds the program. Packaging it and installing it on a watch are not set up here on purpose.

## Watch safety

Community apps need a modified firmware on the watch. Flashing it can go wrong, and this project has not verified a way
to recover a watch afterwards. Nothing in this repository writes to a watch.

## Built on

- [cmf-watch-sdk](https://github.com/fmctools/cmf-watch-sdk) (MIT), pinned to one commit in `watch/Cargo.toml`: the
  watch API, the UI toolkit and the simulator.

## License

Not chosen yet. Until a license file is added, all rights are reserved.
