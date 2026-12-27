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

class WatchSessionTest {
    private val key = PairingKey.of(PairingCode.random())
    private val remembered = mutableListOf<HelloId>()
    private val music = object : Feature {
        val ran = mutableListOf<Action>()
        var title = "One"
        override val topic = Topic.MUSIC
        override fun state() = listOf(Message.Player(Playback.PLAYING, title, "Artist"))
        override fun run(action: Action) = if (action is MusicAction) AckResult.DONE.also { ran += action } else null
    }
    private val session = WatchSession(Pairing(key), listOf(music)) { remembered += it }

    private fun open(epoch: Long = 1, number: Long = 0): FakeWatch {
        val watch = FakeWatch(key)
        val hello = watch.hello(epoch, number)
        watch.welcomed(hello, session.receive(hello).single())
        return watch
    }

    @Test
    fun `sync brings the state and then its changes`() {
        val watch = open()
        assertEquals(listOf(Message.Player(Playback.PLAYING, "One", "Artist")), watch.hear(session.receive(watch.say(Message.Sync(Topic.MUSIC)))))
        music.title = "Two"
        assertEquals(listOf(Message.Player(Playback.PLAYING, "Two", "Artist")), watch.hear(session.changed(Topic.MUSIC)))
        assertTrue(session.changed(Topic.MUSIC).isEmpty(), "the watch knows it already")
        assertTrue(session.changed(Topic.MAP).isEmpty())
        watch.hear(session.receive(watch.say(Message.Sync(Topic.NONE)))).let { assertEquals(listOf(Message.Pong), it) }
        assertTrue(session.changed(Topic.MUSIC).isEmpty(), "nobody is looking")
    }

    @Test
    fun `a command runs once and is answered before the new state`() {
        val watch = open()
        watch.hear(session.receive(watch.say(Message.Sync(Topic.MUSIC))))
        val command = watch.say(Message.Command(7, MusicAction.NEXT))
        val answer = watch.hear(session.receive(command))
        assertEquals(Message.Ack(7, AckResult.DONE), answer[0])
        assertTrue(answer[1] is Message.Player)
        assertTrue(session.receive(command).isEmpty(), "a repeated frame")
        assertEquals(listOf<Action>(MusicAction.NEXT), music.ran)
    }

    @Test
    fun `a command without a feature is unsupported`() {
        val bare = WatchSession(Pairing(key), emptyList()) {}
        val watch = FakeWatch(key)
        val hello = watch.hello(1, 0)
        watch.welcomed(hello, bare.receive(hello).single())
        val answer = watch.hear(bare.receive(watch.say(Message.Command(1, MusicAction.PLAY))))
        assertEquals(Message.Ack(1, AckResult.UNSUPPORTED), answer[0])
    }

    @Test
    fun `a hello counts once, also after a restart`() {
        val hello = FakeWatch(key).hello(4, 2)
        assertEquals(1, session.receive(hello).size)
        assertEquals(listOf(HelloId(4, 2)), remembered)
        assertTrue(session.receive(hello).isEmpty())
        assertTrue(session.receive(FakeWatch(key).hello(4, 1)).isEmpty())
        val restarted = WatchSession(Pairing(key, remembered.last()), emptyList()) {}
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
        val late = watch.say(Message.Command(1, MusicAction.NEXT))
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
