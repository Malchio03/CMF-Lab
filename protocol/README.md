# Watch-phone protocol, version 2

Status: draft. Implemented in Rust (`watch/protocol`) and in Python (`scripts/cmflab.py`, for tests).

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
| `01` | SYNC | watch → phone | `topic:u8`, then `player:u8` if the topic is 1, `page:u8` if it is 2, `chat:u16 page:u8` if it is 4, or `player:u8 part:u8` if it is 5 |
| `02` | COMMAND | watch → phone | `id:u16 action:u8`, then what the action needs |
| `03` | PING | watch → phone | none |
| `81` | ACK | phone → watch | `id:u16 result:u8` |
| `82` | PONG | phone → watch | none |
| `83` | PLAYER | phone → watch | `player:u8 playback:u8 volume:u8 speed:u8 position:u16 duration:u16 title artist` |
| `84` | CHAT | phone → watch | `index:u8 count:u8`, then `chat:u16 name preview` unless the count is 0 |
| `85` | CHAT TEXT | phone → watch | `chat:u16 page:u8 pages:u8`, then `part:u8 parts:u8 text` unless `pages` is 0 |
| `86` | REPLIES | phone → watch | `open:u8 count:u8`, then so many texts |
| `87` | DIRECTIONS | phone → watch | `state:u8 turn:u8 distance:u16 remaining:u32 minutes:u16 street` |
| `88` | MAP | phone → watch | `part:u8 parts:u8`, then lines unless `parts` is 0 |
| `89` | COVER | phone → watch | `part:u8 parts:u8`, then `number:u16` and 96 bytes of the picture unless `parts` is 0 |

| Field | Values |
|---|---|
| `topic` | 0 none, 1 one music player, 2 messages (the list of chats), 3 map, 4 one chat, 5 the cover of what a player plays |
| `id` | 1 to 65535, then 1 again |
| `action` | 1 play, 2 pause, 3 next, 4 previous, each followed by `player:u8`; 5 reply, by `chat:u16 text`; 6 volume, by `player:u8 level:u8`; 7 end the trip |
| `player` | 1 Spotify, 2 Metrolist |
| `level`, `volume` | 0 to 100; a `volume` of 255 cannot be changed |
| `speed` | how fast `position` moves, in tenths: 10 is normal, 0 stands still |
| `position`, `duration` | seconds; a `duration` of 0 is unknown |
| `result` | 0 done, 1 unsupported, 2 no target (no player, or what the command was about is gone), 3 failed |
| `playback` | 0 nothing to play, 1 paused, 2 playing |
| `chat` | 1 to 65535, chosen by the phone |
| `state` | 0 no destination, 1 finding the way, 2 under way, 3 off the route, 4 arrived, 5 no way found |
| `turn` | 0 straight on, 1 slightly left, 2 left, 3 sharp left, 4 slightly right, 5 right, 6 sharp right, 7 turn round, 8 roundabout, 9 arrive, 10 unknown: then `street` has the whole instruction |
| `minutes` | to the destination; 65535 if unknown |
| `distance`, `remaining` | metres to the next turn and to the destination; a `distance` of 65535 also means more, and 0 means here or unknown |
| `index`, `page`, `part` | from 0, always less than `count`, `pages` or `parts`; 0 if that is 0. The `page` of a SYNC can be any |
| `count` | of all chats, at most 40; for REPLIES at most 4 |
| `pages` | of the text of a chat, at most 16, where 0 means that the chat is gone |
| `open` | 1 if the chat takes a reply; 0 if it does not, and then `count` is 0 |
| `parts` | of a page of text 1 or 2; of a map at most 3, where 0 means an empty map |

A text is one length byte and that many bytes of UTF-8. The sender cuts longer text at a character boundary.

| Text | Most bytes |
|---|---|
| `title` | 56 |
| `artist` | 37 |
| `name` | 32 |
| `preview` | 64 |
| `text` of a chat, per part | 96 |
| `text` of a reply | 96, and at least 1 |
| a reply to choose from | 24, and at least 1 |
| `street` | 48; the destination while there is no next turn |

### Chats

The phone gives a chat a number when it appears and never uses that number for another one while the watch could still
mean the old one. After a restart it begins at a random number, for the same reason: a reply must not reach the wrong
person. A chat that is gone keeps no number; a reply to it ends with "no target".

A reply carries its text, whether the user typed it or chose it, and not its place in the list. What the user read on
the watch is what is sent, even if the list of replies was changed on the phone in the meantime.

The state of topic 2 is one CHAT for each chat on the page, the newest first: page 0 has the indexes 0 to 3, page 1
those from 4 to 7. The state of topic 4 is the parts of one page of the text and then REPLIES. Page 0 has the newest
messages, and within a page the oldest comes first. None is longer than the four messages that the SDK's incoming queue
holds; that is why there are pages.

If the page that the watch asked for does not exist, the phone sends the last one. The watch accepts another page than
its own only if its own is past the end. Any other is an answer to what it showed before.

### Music

The watch names the player in every command, because the user looks at one player while another one may be the one that
is heard. The volume is a level and not a step, so an outdated screen cannot make it louder than what the user chose.

The watch moves the position on by itself, with `speed`. The phone therefore sends nothing while a track just plays, and
a new PLAYER when the position jumps. `speed` is rounded, so at 1.25 the watch slowly gets ahead; the answer to the next
PING corrects it.

### Map

The phone draws the map and the watch only connects points. A line is one byte, whose highest bit marks the route and
whose other bits count the points, from 2 to 127, followed by `x:i8 y:i8` for each point. The user is at 0, 0 and moves
upwards; one unit is two pixels, `x` grows to the right and `y` downwards. A line that does not fit in a part goes on in
the next one, where its last point is repeated. The lines of a part fill it exactly.

The state of topic 3 is DIRECTIONS and then, in the states 2 and 3, the parts of the map. The watch draws the map when
the last part is there.

A receiver drops a message it cannot decode. Lengths are exact: missing or extra bytes make a message invalid.

### Cover

The picture of a track has 120 by 120 pixels in 75 parts, or `parts` is 0 because there is none. It consists of squares of
4 by 4 pixels, row by row, 30 in a row, 8 bytes each: two colours in RGB565 (`u16` each), then 2 bits for each pixel, row
by row, a byte for a row, the left pixel in the lowest bits. 0 is the first colour, 1 the second, 2 is two thirds of the
first and one third of the second, 3 the other way round. This is DXT1 without its special case for transparent pixels.
It needs 4 bits for a pixel instead of 16, and any part can be drawn without the others.

The state of topic 5 is PLAYER and then up to 3 parts, beginning with the `part` of the SYNC: the watch can hold 4 messages. It
asks for 0, 3, 6 and so on, and keeps asking for the last group when it has them all, so that a new picture is noticed. `number`
is made from the picture: with another number the watch begins again.

SYNC names what the watch shows. The phone answers with the present state of that topic and then sends its changes,
until the next SYNC. Nothing is sent for screens that nobody is looking at. Topic `none` has no state: the answer is
PONG.

The answer to PING is PONG, or the present state if it is not what the watch shows. A change that the phone's system
does not report reaches the watch this way, after ten quiet seconds at the latest.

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
