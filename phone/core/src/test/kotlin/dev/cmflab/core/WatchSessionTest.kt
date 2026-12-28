package dev.cmflab.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

/** The watch's side, only as much as the tests need. */
class FakeWatch(private val key: PairingKey) {
    private var channel: Channel? = null

    fun hello(epoch: Long, number: Long): ByteArray {
        val body = Wire.start(Wire.HELLO) + u32(epoch) + u32(number)
        return body + Hkdf.hmac(Hkdf.expand(key.toBytes(), "cmflab v2 handshake"), body).copyOf(Wire.TAG)
    }

    fun welcomed(hello: ByteArray, welcome: ByteArray) {
        val session = Hkdf.extract(hello.copyOfRange(4, 12) + welcome.copyOfRange(4, 20), key.toBytes())
        channel = Channel(Hkdf.expand(session, "cmflab v2 watch to phone"), Hkdf.expand(session, "cmflab v2 phone to watch"))
    }

    fun say(message: Message) = checkNotNull(channel?.seal(message.encode()))
    fun hear(frames: List<ByteArray>) = frames.map { Message.decode(checkNotNull(channel?.open(it)) { "refused" }) }
}

private val NEXT = MusicAction(PlayerId.SPOTIFY, Control.NEXT)
private val SYNC = Message.Sync(Topic.MUSIC, player = PlayerId.SPOTIFY)

class WatchSessionTest {
    private val key = PairingKey.of(PairingCode.random())
    private val remembered = mutableListOf<HelloId>()
    private val music = object : Feature {
        val ran = mutableListOf<Action>()
        var player = Message.Player(PlayerId.SPOTIFY, Playback.PLAYING, "One", "Artist", speed = 10, position = 30)
        var onRun = {}
        override fun state(shown: Message.Sync) = if (shown.topic == Topic.MUSIC) listOf(player) else null
        override fun run(action: Action) = if (action is MusicAction) AckResult.DONE.also { ran += action; onRun() } else null
    }
    private var now = 0L
    private val session = WatchSession(Pairing(key), listOf(music), { now }) { remembered += it }

    private fun open(epoch: Long = 1, number: Long = 0): FakeWatch {
        val watch = FakeWatch(key)
        val hello = watch.hello(epoch, number)
        watch.welcomed(hello, session.receive(hello).single())
        return watch
    }

    @Test
    fun `sync brings the state and then its changes`() {
        val watch = open()
        assertEquals(listOf(music.player), watch.hear(session.receive(watch.say(SYNC))))
        music.player = music.player.copy(title = "Two")
        assertEquals(listOf(music.player), watch.hear(session.changed()))
        assertTrue(session.changed().isEmpty(), "the watch knows it already")
        watch.hear(session.receive(watch.say(Message.Sync(Topic.NONE)))).let { assertEquals(listOf(Message.Pong), it) }
        assertTrue(session.changed().isEmpty(), "nobody is looking")
    }

    @Test
    fun `a track that just plays is no news, a jump is`() {
        val watch = open()
        watch.hear(session.receive(watch.say(SYNC)))
        for (second in 1..60) {
            now = second * 1000L
            music.player = music.player.copy(position = 30 + second)
            assertTrue(session.changed().isEmpty(), "after $second s")
        }
        music.player = music.player.copy(position = 10)
        assertEquals(listOf(music.player), watch.hear(session.changed()))
        now += 60_000 // it stands still, although it said that it plays
        assertEquals(listOf(music.player), watch.hear(session.changed()))
    }

    @Test
    fun `a ping also brings what nobody reported`() {
        val watch = open()
        watch.hear(session.receive(watch.say(SYNC)))
        fun ping() = watch.hear(session.receive(watch.say(Message.Ping)))
        assertEquals(listOf(Message.Pong), ping())
        music.player = music.player.copy(volume = 20)
        assertEquals(listOf(music.player), ping())
        assertEquals(listOf(Message.Pong), ping())
        // 1.25 times as fast, which is told as 1.3
        music.player = music.player.copy(speed = 13)
        watch.hear(session.changed())
        var told = music.player.position to now
        for (second in 10..600 step 10) {
            now = second * 1000L
            music.player = music.player.copy(position = 30 + second * 5 / 4)
            if (ping() != listOf(Message.Pong)) told = music.player.position to now
            val seen = told.first + (now - told.second) * 13 / 10_000
            assertTrue(seen - music.player.position in -2..2, "after $second s")
        }
    }

    @Test
    fun `what a command changes is told after its answer and only once`() {
        val watch = open()
        watch.hear(session.receive(watch.say(SYNC)))
        music.onRun = {
            music.player = music.player.copy(title = "Two")
            assertTrue(session.changed().isEmpty())
        }
        val answer = watch.hear(session.receive(watch.say(Message.Command(1, NEXT))))
        assertEquals(listOf(Message.Ack(1, AckResult.DONE), music.player), answer)
        assertTrue(session.changed().isEmpty())
    }

    @Test
    fun `a command runs once and is answered before the new state`() {
        val watch = open()
        watch.hear(session.receive(watch.say(SYNC)))
        val command = watch.say(Message.Command(7, NEXT))
        val answer = watch.hear(session.receive(command))
        assertEquals(Message.Ack(7, AckResult.DONE), answer[0])
        assertTrue(answer[1] is Message.Player)
        assertTrue(session.receive(command).isEmpty(), "a repeated frame")
        assertEquals(listOf<Action>(NEXT), music.ran)
    }

    @Test
    fun `a command without a feature is unsupported`() {
        val bare = WatchSession(Pairing(key), emptyList(), { 0 }) {}
        val watch = FakeWatch(key)
        val hello = watch.hello(1, 0)
        watch.welcomed(hello, bare.receive(hello).single())
        val answer = watch.hear(bare.receive(watch.say(Message.Command(1, NEXT))))
        assertEquals(Message.Ack(1, AckResult.UNSUPPORTED), answer[0])
    }

    @Test
    fun `a hello counts once, also after a restart`() {
        val hello = FakeWatch(key).hello(4, 2)
        assertEquals(1, session.receive(hello).size)
        assertEquals(listOf(HelloId(4, 2)), remembered)
        assertTrue(session.receive(hello).isEmpty())
        assertTrue(session.receive(FakeWatch(key).hello(4, 1)).isEmpty())
        val restarted = WatchSession(Pairing(key, remembered.last()), emptyList(), { 0 }) {}
        assertTrue(restarted.receive(hello).isEmpty())
        assertEquals(1, restarted.receive(FakeWatch(key).hello(5, 0)).size)
    }

    @Test
    fun `a new hello does not end the session until it is used`() {
        val watch = open()
        watch.hear(session.receive(watch.say(Message.Ping)))
        session.receive(FakeWatch(key).hello(2, 0)) // recorded, held back and delivered now, for example
        assertEquals(listOf(Message.Pong), watch.hear(session.receive(watch.say(Message.Ping))))
        val next = open(3)
        assertEquals(listOf(Message.Pong), next.hear(session.receive(next.say(Message.Ping))))
        assertTrue(session.receive(watch.say(Message.Ping)).isEmpty(), "the old session is over")
    }

    @Test
    fun `a command queued before the link dropped does not run`() {
        val watch = open()
        watch.hear(session.receive(watch.say(Message.Ping)))
        assertTrue(session.isOpen)
        val late = watch.say(Message.Command(1, NEXT))
        session.linkLost()
        assertTrue(session.receive(late).isEmpty())
        assertTrue(music.ran.isEmpty())
        assertFalse(session.isOpen)
    }

    @Test
    fun `strangers get no answer`() {
        open()
        val stranger = FakeWatch(PairingKey.of(PairingCode.random()))
        val frames = listOf(ByteArray(0), ByteArray(128) { -1 }, stranger.hello(9, 9), "CL".encodeToByteArray())
        frames.forEach { assertTrue(session.receive(it).isEmpty()) }
        assertEquals(1, remembered.size)
    }
}
