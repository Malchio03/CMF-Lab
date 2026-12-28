"""The CMF Lab protocol in Python, written from protocol/README.md and not from the Rust or Kotlin code.

It serves the test vectors, the fake phone and the end-to-end tests. Needs the `cryptography` package.
"""

import hashlib
import hmac
import secrets
import struct
import zlib

from cryptography.exceptions import InvalidTag
from cryptography.hazmat.primitives import padding
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes
from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305

MAGIC, VERSION = b"CL", 2
HELLO, SEALED, WELCOME = 0x01, 0x02, 0x81
SYNC, COMMAND, PING, ACK, PONG, PLAYER = 0x01, 0x02, 0x03, 0x81, 0x82, 0x83
CHAT, CHAT_TEXT, REPLIES, DIRECTIONS, MAP, COVER = 0x84, 0x85, 0x86, 0x87, 0x88, 0x89
TOPICS = {"none": 0, "music": 1, "messages": 2, "map": 3, "chat": 4, "cover": 5}
COVER_SIDE, COVER_PARTS, COVER_PART_LEN, COVER_PARTS_AT_ONCE = 120, 75, 96, 3
ACTIONS = {"play": 1, "pause": 2, "next": 3, "previous": 4, "reply": 5, "volume": 6, "end_trip": 7}
PLAYERS = {"spotify": 1, "metrolist": 2}
VOLUME_FIXED = 255
RESULTS = {"done": 0, "unsupported": 1, "no_target": 2, "failed": 3}
PLAYBACKS = {"none": 0, "paused": 1, "playing": 2}
TITLE_MAX, ARTIST_MAX = 56, 37
NAME_MAX, PREVIEW_MAX, TEXT_MAX, STREET_MAX = 32, 64, 96, 48
REPLY_MAX, QUICK_REPLY_MAX = 96, 24
NAVIGATION = {"idle": 0, "searching": 1, "underway": 2, "off_route": 3, "arrived": 4, "failed": 5}
TURNS = ["straight", "slight_left", "left", "sharp_left", "slight_right", "right", "sharp_right", "u_turn", "roundabout", "arrive", "unknown"]


def with_check_digits(digits):
    """22 digits and the 2 that make the whole number leave 1 when divided by 97."""
    return digits + f"{98 - int(digits) * 100 % 97:02}"


def new_code():
    return with_check_digits(f"{secrets.randbelow(10**22):022}")


def extract(salt, secret):
    return hmac.digest(salt, secret, hashlib.sha256)


def expand(key, purpose):
    return hmac.digest(key, purpose + b"\x01", hashlib.sha256)  # one block of HKDF-Expand is 32 bytes


def pairing_key(code):
    return extract(b"cmflab v2 pairing", code.encode())


def tag(key, data):
    return hmac.digest(expand(key, b"cmflab v2 handshake"), data, hashlib.sha256)[:16]


def make_hello(key, epoch, number):
    body = MAGIC + bytes([VERSION, HELLO]) + struct.pack("<II", epoch, number)
    return body + tag(key, body)


def read_hello(key, data):
    """(epoch, number), or None if the HELLO does not come from someone who knows the key."""
    if len(data) != 28 or data[:4] != MAGIC + bytes([VERSION, HELLO]):
        return None
    if not hmac.compare_digest(tag(key, data[:12]), data[12:]):
        return None
    return struct.unpack("<II", data[4:12])


def make_welcome(key, hello, nonce):
    body = MAGIC + bytes([VERSION, WELCOME]) + nonce
    return body + tag(key, hello + body)


def session_keys(key, hello, nonce):
    """The keys (watch to phone, phone to watch)."""
    session = extract(hello[4:12] + nonce, key)
    return expand(session, b"cmflab v2 watch to phone"), expand(session, b"cmflab v2 phone to watch")


class Channel:
    """One side of a session."""

    def __init__(self, seal_key, open_key):
        self.sealer, self.opener = ChaCha20Poly1305(seal_key), ChaCha20Poly1305(open_key)
        self.next = self.expected = 0

    @staticmethod
    def nonce(counter):
        return bytes(4) + struct.pack("<Q", counter)

    def seal(self, plain):
        header = MAGIC + bytes([VERSION, SEALED]) + struct.pack("<I", self.next)
        frame = header + self.sealer.encrypt(self.nonce(self.next), plain, header)
        self.next += 1
        return frame

    def open(self, frame):
        """The message, or None for a frame that is forged, replayed or something else."""
        if not 24 <= len(frame) <= 128 or frame[:4] != MAGIC + bytes([VERSION, SEALED]):
            return None
        (counter,) = struct.unpack("<I", frame[4:8])
        if counter < self.expected:
            return None
        try:
            plain = self.opener.decrypt(self.nonce(counter), frame[8:], frame[:8])
        except InvalidTag:
            return None
        self.expected = counter + 1
        return plain


def text(value, limit):
    data = value.encode()[:limit].decode(errors="ignore").encode()
    return bytes([len(data)]) + data


def encode(kind, **f):
    """The bytes of a message; the names are those of protocol/vectors.json."""
    match kind:
        case "sync":
            topic = bytes([SYNC, TOPICS[f["topic"]]])
            match f["topic"]:
                case "music":
                    return topic + bytes([PLAYERS[f["player"]]])
                case "messages":
                    return topic + bytes([f["page"]])
                case "chat":
                    return topic + struct.pack("<HB", f["chat"], f["page"])
                case "cover":
                    return topic + bytes([PLAYERS[f["player"]], f["part"]])
            return topic
        case "command":
            command = struct.pack("<BHB", COMMAND, f["id"], ACTIONS[f["action"]])
            match f["action"]:
                case "reply":
                    return command + struct.pack("<H", f["chat"]) + text(f["text"], REPLY_MAX)
                case "volume":
                    return command + bytes([PLAYERS[f["player"]], f["level"]])
                case "end_trip":
                    return command
            return command + bytes([PLAYERS[f["player"]]])
        case "ping":
            return bytes([PING])
        case "ack":
            return struct.pack("<BHB", ACK, f["id"], RESULTS[f["result"]])
        case "pong":
            return bytes([PONG])
        case "player":
            state = bytes([PLAYER, PLAYERS[f["player"]], PLAYBACKS[f["playback"]], f["volume"], f["speed"]])
            state += struct.pack("<HH", f["position"], f["duration"])
            return state + text(f["title"], TITLE_MAX) + text(f["artist"], ARTIST_MAX)
        case "no_chats":
            return bytes([CHAT, 0, 0])
        case "chat":
            start = struct.pack("<BBBH", CHAT, f["index"], f["count"], f["chat"])
            return start + text(f["name"], NAME_MAX) + text(f["preview"], PREVIEW_MAX)
        case "chat_gone":
            return struct.pack("<BHBB", CHAT_TEXT, f["chat"], 0, 0)
        case "chat_text":
            start = struct.pack("<BHBB", CHAT_TEXT, f["chat"], f["page"], f["pages"])
            return start + bytes([f["part"], f["parts"]]) + text(f["text"], TEXT_MAX)
        case "replies":
            return bytes([REPLIES, f["open"], len(f["texts"])]) + b"".join(text(t, QUICK_REPLY_MAX) for t in f["texts"])
        case "directions":
            numbers = f["distance"], f["remaining"], f["minutes"]
            start = bytes([DIRECTIONS, NAVIGATION[f["state"]], TURNS.index(f["turn"])])
            return start + struct.pack("<HIH", *numbers) + text(f["street"], STREET_MAX)
        case "map":
            lines = b""
            for line in f["lines"]:
                lines += bytes([len(line["points"]) | (0x80 if line["route"] else 0)])
                lines += b"".join(struct.pack("bb", *point) for point in line["points"])
            return bytes([MAP, f["part"], f["parts"]]) + lines
        case "no_cover":
            return bytes([COVER, 0, 0])
        case "cover":
            return struct.pack("<BBBH", COVER, f["part"], COVER_PARTS, f["number"]) + bytes.fromhex(f["squares"])
    raise ValueError(kind)


STUB_IV = bytes.fromhex("5051525354555657606162636465665a")


def stub_frame(key, opcode, plain):
    """The SDK firmware's envelope around app messages: docs/abi-1.4.md, "Writing a host", in the SDK."""
    pad = padding.PKCS7(128).padder()
    data = pad.update(plain + struct.pack("<I", zlib.crc32(plain))) + pad.finalize()
    aes = Cipher(algorithms.AES(key), modes.CBC(STUB_IV)).encryptor()
    body = aes.update(data) + aes.finalize()
    return struct.pack(">BHHHHH", 0xF5, len(body), 0xFFFF, 1, 1, opcode) + body
