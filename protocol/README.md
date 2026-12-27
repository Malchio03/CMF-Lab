# Watch-phone protocol, version 1

Status: draft. Implemented on the watch side in `watch/protocol`; the Android side does not exist yet.

The transport is the SDK's app message channel: `Api::send` / `Api::recv` on the watch, one BLE frame per message.
It carries 1 to 128 bytes per message and holds at most 4 messages in each direction. Every message below fits in one
frame, so there is no fragmentation.

## Frame

All integers are little-endian.

| Offset | Size | Field | Meaning |
|---|---|---|---|
| 0 | 2 | `magic` | `43 4C` ("CL"). Anything else is not ours |
| 2 | 1 | `version` | `01` |
| 3 | 1 | `kind` | See the table below |
| 4 | 4 | `session` | Chosen by the phone for each connection. `0` only in HELLO |
| 8 | 2 | `id` | Command id in COMMAND and ACK, `0` in every other kind |
| 10 | n | `payload` | Depends on `kind` |

| Kind | Name | Direction | Payload |
|---|---|---|---|
| `01` | HELLO | watch → phone | none |
| `02` | COMMAND | watch → phone | `action:u8` |
| `81` | WELCOME | phone → watch | none; `session` is the new session |
| `82` | ACK | phone → watch | `result:u8`; `id` is the command's |
| `83` | STATE | phone → watch | `playback:u8 title_len:u8 title artist_len:u8 artist` |

| Field | Values |
|---|---|
| `action` | 1 play, 2 pause, 3 next, 4 previous |
| `result` | 0 done, 1 unsupported, 2 no player, 3 failed |
| `playback` | 0 nothing to play, 1 paused, 2 playing |

`title` is at most 64 bytes of UTF-8 and `artist` at most 48. The sender cuts longer text at a character boundary.

A receiver drops a message it cannot decode. Lengths are exact: missing or extra bytes make a message invalid.

## Delivery rules

1. **A command runs at most once.** The watch never sends a command a second time. "Next" is not idempotent: a retry
   after a lost ACK would skip two tracks.
2. **Play and pause are separate actions.** A toggle would do the opposite of what the user asked whenever the watch
   shows an outdated state.
3. **Each connection has its own session.** The phone picks a random non-zero `session` when the watch connects and
   sends WELCOME, then STATE. It ignores a COMMAND from any other session.
4. **A lost link settles nothing.** A command without an ACK when the session ends has an *unknown* outcome. The watch
   shows the STATE that follows the new WELCOME instead of guessing.
5. **The phone removes duplicates.** It remembers the ids it has run in the current session, answers a repeated id with
   the same ACK and does not run it again.

Rule 3 is there because of the transport. `Api::send` returning `0` means "queued", not "delivered". In the SDK
revision this project pins, the firmware stub does not empty its outgoing queue when the link drops
(`fw/wp2-stub/src/ble.rs`, `drain` and `frame_c`), so a queued command can still leave after a reconnection. This
comes from reading the code and has not been reproduced on a device or in the emulator.

## Connection

```mermaid
sequenceDiagram
    participant W as Watch
    participant P as Phone
    W->>P: HELLO (session 0)
    P->>W: WELCOME (session A)
    P->>W: STATE (session A)
    W->>P: COMMAND next (session A, id 1)
    P->>W: ACK done (session A, id 1)
    P->>W: STATE (session A)
    Note over W,P: link lost with id 2 not acknowledged
    P->>W: WELCOME (session B)
    P->>W: STATE (session B)
    Note over W: id 2 is "unknown", never sent again
```

While it has no session, the watch repeats HELLO every 3 seconds.

The watch has no event for a lost link: it finds out when `Api::send` answers `-107`. Until then it can show "Connected"
for a phone that is gone, and even the first command after that may still be accepted into the queue.

## Privacy

The SDK documents that any device in Bluetooth range can read the pairing secret, and with it every app message. Track
titles therefore travel without real confidentiality, and any nearby device could send messages that look like the
phone's. Message contents (WhatsApp previews, for example) must not use this protocol until it has its own encryption
and authentication.

## Test vectors

`vectors.json` holds valid messages with their bytes, and invalid ones with the expected error. Every implementation
must pass all of them, so the watch and the phone cannot drift apart. Change the vectors and this document in the same
commit.
