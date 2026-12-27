# Architecture

```mermaid
flowchart LR
    subgraph watch [Watch, Rust]
        view[music::view] --> remote[music::remote]
        run[music::run] --> view
        run --> remote
        remote --> codec[cmflab-protocol]
        run --> api[SDK Api]
    end
    subgraph phone [Phone]
        fake[fake_phone.py, today]
        app[Android companion, planned]
    end
    api <-->|app messages, 128 bytes at most| phone
    spec[protocol/: specification and vectors] -.-> codec
    spec -.-> fake
    spec -.-> app
```

## Decisions

### Logic, drawing and hardware are separate

`remote` decides, `view` draws, `run` talks to the SDK. Only `run` needs a watch or a simulator, so the rules of the
protocol are covered by tests that finish in milliseconds. The cost is one more layer than a single `main` function.

### The specification comes before the code

The watch side is Rust and the phone side will be Kotlin, so they cannot share an implementation. They share
`protocol/vectors.json` instead: the same bytes, tested on both sides. Generating both codecs from a schema (Protocol
Buffers, for example) would avoid writing them by hand, but it adds a dependency and a runtime to a program limited to
128 KiB, for a handful of messages. The vectors are written by a third implementation in Python, so that a
misunderstanding of the specification cannot hide in both the code and its expected results.

### Everything between watch and phone is encrypted by us

The SDK's own encryption uses a key that any Bluetooth client nearby can ask for. CMF Lab adds its own: a 24-digit code
typed once, HKDF-SHA256 for the keys, ChaCha20-Poly1305 for the messages, a growing counter against replays. The watch
has no random generator, which shapes the handshake; `protocol/README.md` explains how, and what is still exposed. The
primitives come from RustCrypto: writing them here would add risk and nothing else.

### Commands run at most once

The transport can lose a message, deliver it late, or leave the sender without an answer. Two choices are possible:
retry and risk running a command twice, or never retry and risk not running it. A lost "next" costs the user one more
tap; a doubled one skips a track they wanted. CMF Lab never retries, and reads the player's real state after every
reconnection. `protocol/README.md` has the full rules.

### The phone does the heavy work

A watch app gets 128 KiB for code and data, an 8 KiB stack and 128-byte messages, and it runs only while it is on the
screen. Media sessions, notifications, map data and routing belong to the phone, which sends the watch what it needs to
draw.

### What stays out of this repository

- Firmware images, and tools that write to a watch.
- Code from `cmf-watch-utils`, which is AGPL-3.0: it may be used as a separate tool, not copied.
- Code from other community apps. CMF Lab depends on the SDK and writes its own applications.
