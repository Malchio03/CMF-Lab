"""Whole ways through the real app in the simulator."""

import pathlib
import tempfile
import time
import unittest

from tests.simulator import CODE, Peer, Watch, cmflab, new_phone, tap, typed, written

PAIR = f"wait 200; {tap('music')}; {typed(CODE)}; wait 1200; "


class SessionTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def watch(self, script, fresh=False):
        watch = Watch(self.folder, script, fresh, self._testMethodName)
        self.addCleanup(watch.stop)
        return watch

    def test_pairing_then_music(self):
        watch = self.watch(PAIR + f"{tap('music')}; wait 900; shot music; {tap('next')}; wait 900; {tap('play')}; wait 900; b; wait 200; b", fresh=True)
        phone = new_phone(self.folder)
        peer = Peer(watch.port, phone)
        log = watch.finish()
        self.assertEqual(peer.commands(), [cmflab.ACTIONS["next"], cmflab.ACTIONS["pause"]])
        player = phone.players["spotify"]
        self.assertEqual((player.track, player.playing), (1, False))
        self.assertEqual([e["reason"] for e in log if e["ev"] == "end"], ["exit"])
        # nothing readable on the air, in either direction
        air = b"".join(peer.frames) + b"".join(bytes.fromhex(e["hex"]) for e in log if e["ev"] == "msg" and "hex" in e)
        self.assertNotIn(b"First Light", air)

    def test_a_reply_goes_to_the_chat_on_the_screen(self):
        script = PAIR + f"{tap('messages')}; wait 600; shot list; {tap('row 2')}; wait 600; shot chat; {tap('quick')}; wait 300; shot replies; {tap('row 3')}; wait 600; shot sent; b; wait 300"
        watch = self.watch(script, fresh=True)
        phone = new_phone(self.folder)
        Peer(watch.port, phone)
        watch.finish()
        self.assertEqual(phone.sent, [("Gruppo di prova", "Arrivo tra 5 minuti")])

    def test_a_reply_can_be_typed(self):
        script = PAIR + (f"{tap('messages')}; wait 600; {tap('row 1')}; wait 600; {tap('write')}; wait 300; {written('sì arrivo')}; shot written; "
                         f"wait 1000; {tap('page')}; {tap('page')}; shot digits; {tap('send')}; wait 600; shot sent; b; wait 300")
        watch = self.watch(script, fresh=True)
        phone = new_phone(self.folder)
        Peer(watch.port, phone)
        watch.finish()
        self.assertEqual(phone.sent, [("Zoë", "Sì arrivo")])

    def test_emoji_can_be_sent(self):
        thumbs, heart = "t 359 234 40; wait 90", "t 233 291 40; wait 90"    # keys of the page of emoji
        page = "; ".join([tap("page")] * 3)
        script = PAIR + (f"{tap('messages')}; wait 600; {tap('row 1')}; wait 600; {tap('write')}; wait 300; {written('ok')}; wait 1000; {tap('space')}; {page}; {thumbs}; {heart}; "
                         f"shot keys; {tap('send')}; wait 600; shot sent; {tap('quick')}; wait 300; shot replies; {tap('hands')}; wait 600; shot thanks; b; wait 300")
        watch = self.watch(script, fresh=True)
        phone = new_phone(self.folder)
        Peer(watch.port, phone)
        watch.finish()
        self.assertEqual(phone.sent, [("Zoë", "Ok 👍❤"), ("Zoë", "🙏")])

    def test_the_crown_turns_the_pages(self):
        script = PAIR + (f"{tap('messages')}; wait 600; shot first; c 1; wait 600; shot second; {tap('row 2')}; wait 600; shot emoji; b; wait 600; {tap('row 1')}; wait 600; shot newest; "
                         f"c -2; wait 600; shot oldest; {tap('quick')}; wait 600; {tap('row 1')}; wait 600; shot sent; b; wait 600; shot back")
        watch = self.watch(script, fresh=True)
        phone = new_phone(self.folder)
        peer = Peer(watch.port, phone)
        watch.finish()
        self.assertEqual(phone.sent, [("Dora", "Sì")])
        pages = [m[-1] for m in peer.heard if m[0] == cmflab.SYNC and m[1] == cmflab.TOPICS["chat"]]
        self.assertEqual((pages[0], pages[-1], max(pages)), (0, 0, 2), "the oldest page, then the newest for the reply")

    def test_the_crown_sets_the_volume_once(self):
        watch = self.watch(PAIR + f"{tap('music')}; wait 600; c 6; wait 700; shot volume; {tap('less')}; wait 700; b; wait 300", fresh=True)
        phone = new_phone(self.folder)
        peer = Peer(watch.port, phone)
        watch.finish()
        levels = [m[5] for m in peer.heard if m[0] == cmflab.COMMAND]
        self.assertEqual(levels, [70, 65])
        self.assertEqual(phone.volume, 65)

    def test_a_swipe_shows_the_cover_and_the_next_one(self):
        swipe = "down 330 200; wait 40; move 280 205; wait 40; move 220 205; wait 40; up 220 205; wait 90"
        script = PAIR + f"{tap('music')}; wait 600; {swipe}; wait 7500; shot cover; wait 7500; shot next; b; wait 300; shot back; b; wait 200; b"
        watch = self.watch(script, fresh=True)
        phone = new_phone(self.folder)
        peer = Peer(watch.port, phone)
        asked = lambda: [m[3] for m in peer.heard if m[:2] == bytes([cmflab.SYNC, cmflab.TOPICS["cover"]])]
        end = time.monotonic() + 20
        while 72 not in asked() and time.monotonic() < end:
            time.sleep(0.05)
        self.assertEqual(asked(), list(range(0, 75, 3)))
        time.sleep(1)
        phone.players["spotify"].run("next")
        peer.say([phone.current.seal(message) for message in phone.state()])
        log = watch.finish()
        self.assertEqual(asked(), 2 * list(range(0, 75, 3)))
        self.assertEqual(peer.commands(), [], "a swipe is no tap")
        self.assertEqual([e["reason"] for e in log if e["ev"] == "end"], ["exit"])

    def test_each_player_gets_its_own_commands(self):
        script = PAIR + f"{tap('metrolist')}; wait 600; {tap('play')}; wait 600; shot metrolist; b; wait 200; {tap('music')}; wait 600; {tap('play')}; wait 600"
        watch = self.watch(script, fresh=True)
        phone = new_phone(self.folder)
        Peer(watch.port, phone)
        watch.finish()
        self.assertEqual({name: player.playing for name, player in phone.players.items()}, {"spotify": False, "metrolist": True})

    def test_a_trip_ends_after_two_taps(self):
        watch = self.watch(PAIR + f"{tap('map')}; wait 600; {tap('end')}; wait 500; shot asked; {tap('end')}; wait 600; shot ended", fresh=True)
        phone = new_phone(self.folder)
        peer = Peer(watch.port, phone)
        watch.finish()
        self.assertEqual(peer.commands(), [cmflab.ACTIONS["end_trip"]])
        self.assertFalse(phone.travelling)

    def test_the_map_follows_the_user(self):
        watch = self.watch(PAIR + f"{tap('map')}; wait 600; shot start; wait 1500; shot turned; wait 1500; shot arrived; b; wait 300", fresh=True)
        phone = new_phone(self.folder)
        peer = Peer(watch.port, phone)
        while phone.topic != "map":
            time.sleep(0.02)
        time.sleep(0.8)
        for pause in (0.1,) * 7 + (1.5,) + (0.1,) * 3:
            peer.say(phone.walk())
            time.sleep(pause)
        watch.finish()
        self.assertEqual(phone.walked, 220)
        self.assertEqual(peer.heard[-1][:2], bytes([cmflab.SYNC, cmflab.TOPICS["none"]]), "back in the launcher")
        shots = {name: (pathlib.Path(self.folder) / f"frames/{name}.png").read_bytes() for name in ("start", "turned", "arrived")}
        self.assertEqual(len(set(shots.values())), 3)

    def test_a_wrong_code_never_connects(self):
        watch = self.watch(PAIR + "wait 500", fresh=True)
        phone = new_phone(self.folder)
        phone.pairing.key = bytes(32)
        peer = Peer(watch.port, phone)
        watch.finish()
        self.assertTrue(peer.frames, "the watch said nothing")
        self.assertEqual(peer.heard, [])

    def test_a_restart_uses_the_stored_key_and_a_new_epoch(self):
        phone = new_phone(self.folder)
        first = self.watch(PAIR, fresh=True)
        Peer(first.port, phone)
        first.finish()
        self.assertEqual(phone.pairing.last[0], 1)
        # the first HELLO may find nobody listening yet; the next one is 3 s later
        second = self.watch(f"wait 3600; {tap('music')}; wait 800")
        peer = Peer(second.port, phone)
        second.finish()
        self.assertEqual(phone.pairing.last[0], 2)
        self.assertIn(cmflab.encode("sync", topic="music", player="spotify"), peer.heard)

    def test_a_command_given_while_the_link_is_down_never_runs(self):
        script = PAIR + f"{tap('music')}; wait 700; {tap('next')}; wait 1500; {tap('play')}; wait 400; shot asked; wait 4200; shot unknown; wait 1200"
        watch = self.watch(script, fresh=True)
        phone = new_phone(self.folder)
        peer = Peer(watch.port, phone)
        while not peer.commands():
            time.sleep(0.02)
        time.sleep(0.5)
        # The link drops and comes back. The watch has not noticed, and sends "pause" in the old session.
        peer.disconnect()
        peer.connect()
        heard = len(peer.heard)
        watch.finish()
        self.assertEqual(peer.commands(), [cmflab.ACTIONS["next"]])
        self.assertTrue(phone.players["spotify"].playing)
        self.assertEqual(peer.heard[heard], cmflab.encode("sync", topic="music", player="spotify"), "the new session starts with SYNC")


if __name__ == "__main__":
    unittest.main()
