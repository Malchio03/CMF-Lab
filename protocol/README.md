# Watch-phone protocol, version 2

Status: draft. Implemented in Rust (`watch/protocol`) and in Python (`scripts/cmflab.py`, for tests).

Version 1 had no encryption. Its codec and vectors (`vectors-v1.json`) stay until the watch app moves to version 2.

The transport is the SDK's app message channel: `Api::send` / `Api::recv` on the watch, one BLE frame per message.
It carries 1 to 128 bytes per message and holds at most 4 messages in each direction. Every message below fits in one
frame, so there is no fragmentation. All integers are little-endian.

## Why it has its own encryption

The SDK encrypts app messages with a key that any Bluetooth client in range can ask the watch for (`AT GETSECRET`,
`docs/abi-1.4.md` in the SDK). For our purposes that channel is public: anyone nearby can read it and write to it.
Everything between the watch app and the phone app is therefore encrypted and authenticated again, with a secret that
never crosses the radio.

**Protected against** someone in range who records, changes, repeats, drops or invents messages.

**Not protected against:**

- Someone who sees the code while it is typed, or who reads the storage of the watch or of the phone.
- Traffic analysis. The length, time and direction of messages are visible, and so is the fact that they are CMF Lab's.
- Jamming. Anyone in range can stop messages from arriving.
- A pairing key that leaks later: it decrypts recorded sessions. Preventing that (forward secrecy) takes a
  Diffie-Hellman exchange, which needs randomness that the watch does not have.

## Pairing

The phone draws 22 random digits, adds 2 check digits and shows the 24 digits. The user types them on the watch.

- 22 digits are 73 bits. There is no attempt limit that a recording could not get around, so the code has to resist
  guessing at full speed on the attacker's own computers. A 6-digit code would fall in a fraction of a second.
- The check digits (ISO 7064 MOD 97-10, as in an IBAN: the 24-digit number leaves 1 when divided by 97) let the watch
  refuse a typing mistake at once. Without them it would look like a phone that is out of range.

```text
pairing key = HKDF-Extract(salt = "cmflab v2 pairing", secret = the 24 ASCII digits)          32 bytes
auth key    = HKDF-Expand(pairing key, "cmflab v2 handshake", 32)
```

HKDF and HMAC use SHA-256 everywhere. Both sides store the pairing key and forget the code. A new pairing replaces the
old one.

## Handshake

| HELLO, watch → phone, 28 bytes | |
|---|---|
| 0 | `43 4C 02 01`: "CL", version, type |
| 4 | `epoch:u32 number:u32` |
| 12 | tag: first 16 bytes of HMAC(auth key, bytes 0 to 11) |

| WELCOME, phone → watch, 36 bytes | |
|---|---|
| 0 | `43 4C 02 81` |
| 4 | `nonce`: 16 random bytes |
| 20 | tag: first 16 bytes of HMAC(auth key, the whole HELLO followed by bytes 0 to 19) |

```text
session key    = HKDF-Extract(salt = epoch ‖ number ‖ nonce, secret = pairing key)
watch to phone = HKDF-Expand(session key, "cmflab v2 watch to phone", 32)
phone to watch = HKDF-Expand(session key, "cmflab v2 phone to watch", 32)
```

The watch has no random generator, so each side contributes what it can. The phone's nonce is unpredictable and makes
the keys new. The watch's `(epoch, number)` only has to be **unique**, which is enough to tell the answer to this HELLO
from a recording.

1. The watch raises `epoch` in its storage when the app starts, *before* the first HELLO, and counts `number` up from 0.
   If storage fails it sends nothing: a repeated pair would let someone replay a whole old session.
2. The watch accepts a WELCOME for its latest HELLO only, and only once.
3. The phone answers a HELLO only if `(epoch, number)` is higher than any it accepted for this pairing, and stores it.
4. The phone keeps the running session until the first valid message of the new one arrives.
5. The phone drops its sessions when the Bluetooth link drops.

## Encrypted frame

| Offset | Size | |
|---|---|---|
| 0 | 4 | `43 4C 02 02` |
| 4 | 4 | `counter:u32`, from 0 in each direction and session |
| 8 | n | the message, encrypted; at most 104 bytes |
| 8 + n | 16 | Poly1305 tag |

ChaCha20-Poly1305 (RFC 8439) with the key of the direction. Nonce: 4 zero bytes, then the counter as `u64`. Bytes 0 to
7 are authenticated as associated data.

- A sender uses each counter once, even if the frame is never sent. After the last one the session is over.
- A receiver accepts only counters higher than the last accepted one. Gaps are normal: messages get lost.
- The counter moves only after the tag was checked. Otherwise one forged frame could lock out the real ones.
- A frame that is refused is dropped without an answer.

## Messages

| Kind | Name | Direction | Content after the kind byte |
|---|---|---|---|
| `01` | SYNC | watch → phone | `topic:u8` |
| `02` | COMMAND | watch → phone | `id:u16 action:u8` |
| `03` | PING | watch → phone | none |
| `81` | ACK | phone → watch | `id:u16 result:u8` |
| `82` | PONG | phone → watch | none |
| `83` | PLAYER | phone → watch | `playback:u8 title_len:u8 title artist_len:u8 artist` |

| Field | Values |
|---|---|
| `topic` | 0 none, 1 music, 2 messages, 3 map |
| `id` | 1 to 65535, then 1 again |
| `action` | 1 play, 2 pause, 3 next, 4 previous |
| `result` | 0 done, 1 unsupported, 2 no target (no player, or what the command was about is gone), 3 failed |
| `playback` | 0 nothing to play, 1 paused, 2 playing |

`title` is at most 60 bytes of UTF-8 and `artist` at most 40. The sender cuts longer text at a character boundary.

A receiver drops a message it cannot decode. Lengths are exact: missing or extra bytes make a message invalid.

SYNC names what the watch shows. The phone answers with the present state of that topic and then sends its changes,
until the next SYNC. Nothing is sent for screens that nobody is looking at. Topic `none` has no state: the answer is
PONG.

## Delivery rules

1. **A command runs at most once.** The watch never sends a command a second time. "Next" is not idempotent: a retry
   after a lost ACK would skip two tracks.
2. **Play and pause are separate actions.** A toggle would do the opposite of what the user asked whenever the watch
   shows an outdated state.
3. **A lost session settles nothing.** A command without an ACK when the session ends has an *unknown* outcome. The
   watch sends SYNC in the next session and shows what the phone answers instead of guessing.
4. **The phone answers a command with ACK, then with the new state.** The counter already keeps a frame from being
   accepted twice, so the phone needs no list of the ids it has run.

Rules 4 and 5 of the handshake matter here too. `Api::send` returning `0` means "queued", not "delivered". In the SDK
revision this project pins, the firmware stub does not empty its outgoing queue when the link drops
(`fw/wp2-stub/src/ble.rs`, `drain` and `frame_c`), so a queued command can still leave after a reconnection. The phone
has forgotten that session by then and cannot decrypt it. This comes from reading the code and has not been reproduced
on a device or in the emulator.

## Connection

```mermaid
sequenceDiagram
    participant W as Watch
    participant P as Phone
    W->>P: HELLO (epoch 7, number 0)
    P->>W: WELCOME (nonce)
    Note over W,P: both derive the session keys
    W->>P: SYNC music
    P->>W: PLAYER
    W->>P: COMMAND next (id 1)
    P->>W: ACK done (id 1)
    P->>W: PLAYER
    W->>P: PING
    P->>W: PONG
    Note over W,P: link lost with id 2 not acknowledged
    W->>P: PING, no answer within 4 s
    Note over W: session over, id 2 is "unknown"
    W->>P: HELLO (epoch 7, number 1)
```

- Without a session, the watch sends a new HELLO every 3 seconds.
- The watch has no event for a lost link, and `Api::send` can still answer `0` after the phone is gone. While the app is
  visible and nothing else arrived for 10 seconds, it sends PING.
- After a PING, a SYNC or a COMMAND, something valid has to arrive within 4 seconds. Otherwise the session is over.
- `Api::send` answering `-107` (no host) ends the session at once.
- A hidden app sends nothing. When it is visible again it sends SYNC.

## Test vectors

`vectors.json` holds messages, codes and one recorded session, with what must be refused. Every implementation must pass
all of them, so the watch and the phone cannot drift apart. `scripts/make_vectors.py` writes the file with a third,
independent implementation based on another cryptographic library. Change the script and this document in the same
commit.
