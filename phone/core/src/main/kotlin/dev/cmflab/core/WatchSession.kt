package dev.cmflab.core

import java.security.SecureRandom
import kotlin.math.abs

/** A pairing as it is stored: the key, and the newest HELLO that was accepted with it. */
data class Pairing(val key: PairingKey, val lastHello: HelloId = HelloId.NONE)

/** Something the watch shows and the phone feeds. */
interface Feature {
    /** Everything the watch needs to draw this now, or null if it is not this feature's. */
    fun state(shown: Message.Sync): List<Message>?

    /** Runs a command, or returns null if it is not one of this feature's. */
    fun run(action: Action): AckResult?
}

/**
 * The phone's side of the protocol: answers the watch and keeps it up to date. It takes and gives frames, and does not
 * know how they travel. Not thread-safe: the caller uses one thread.
 *
 * [clock] gives milliseconds, also while the phone sleeps. [remember] must have stored the id when it returns.
 * Otherwise a recorded HELLO could be used again after a restart.
 */
class WatchSession(
    private val pairing: Pairing,
    private val features: List<Feature>,
    private val clock: () -> Long,
    private val random: SecureRandom = SecureRandom(),
    private val remember: (HelloId) -> Unit,
) {
    private var lastHello = pairing.lastHello
    private var current: Channel? = null
    /** Opened by a HELLO, and unproven until the watch uses it: until then a repeated HELLO could be behind it. */
    private var pending: Channel? = null

    /** What the watch shows. */
    private var shown = NOTHING

    /** What the watch was told last about it, and when. */
    private var told = emptyList<Message>()
    private var toldAt = 0L

    /** While a command runs. Its answer ends with the new state, so nothing has to be told before. */
    private var answering = false

    val isOpen get() = current != null

    /** The frames that answer this one, in order. Anything that does not come from the paired watch gets none. */
    fun receive(frame: ByteArray): List<ByteArray> {
        Handshake.readHello(pairing.key, frame)?.let { return welcome(it, frame) }
        val plain = pending?.open(frame)?.also {
            current = pending
            pending = null
            shown = NOTHING
        } ?: current?.open(frame) ?: return emptyList()
        val message = try {
            Message.decode(plain)
        } catch (_: DecodeException) {
            return emptyList() // a newer watch app, perhaps
        }
        return seal(answer(message))
    }

    /**
     * Something changed on the phone. The frames that tell the watch, if it is about what the watch shows. Android
     * reports many changes that nobody sees, such as the position in a track that just plays: those cost no radio time.
     */
    fun changed(): List<ByteArray> {
        if (answering) return emptyList()
        return seal(news())
    }

    /** What the watch shows, if that is not what it should show by now. */
    private fun news(): List<Message> {
        if (shown == NOTHING) return emptyList()
        val now = present()
        val elapsed = clock() - toldAt
        val known = now.size == told.size && told.zip(now).all { (before, after) -> after.isExpected(before, elapsed) }
        return if (known) emptyList() else tell(now)
    }

    /** The Bluetooth link dropped. A command still queued on the watch must not run when it comes back. */
    fun linkLost() {
        current = null
        pending = null
        shown = NOTHING
    }

    private fun welcome(id: HelloId, hello: ByteArray): List<ByteArray> {
        if (id <= lastHello) return emptyList()
        remember(id)
        lastHello = id
        val (welcome, channel) = Handshake.answer(pairing.key, hello, ByteArray(Handshake.NONCE).also(random::nextBytes))
        pending = channel
        return listOf(welcome)
    }

    private fun answer(message: Message): List<Message> = when (message) {
        // also finds what Android did not report, and a position that drifts because the speed is rounded
        Message.Ping -> news().ifEmpty { listOf(Message.Pong) }
        is Message.Sync -> {
            shown = message
            tell(present())
        }
        is Message.Command -> {
            answering = true
            val result = try {
                features.firstNotNullOfOrNull { it.run(message.action) } ?: AckResult.UNSUPPORTED
            } finally {
                answering = false
            }
            listOf(Message.Ack(message.id, result)) + tell(present())
        }
        else -> emptyList() // ours, not the watch's
    }

    private fun present(): List<Message> = features.firstNotNullOfOrNull { it.state(shown) } ?: listOf(Message.Pong)

    private fun tell(state: List<Message>) = state.also {
        told = it
        toldAt = clock()
    }

    private fun seal(messages: List<Message>): List<ByteArray> {
        val channel = current ?: return emptyList()
        return messages.map { channel.seal(it.encode()) ?: return emptyList() }
    }

    private companion object {
        val NOTHING = Message.Sync(Topic.NONE)

        /** Seconds. Players round, and the two clocks are read at different moments. */
        const val CLOSE = 2

        /** Whether the watch, which was told [before] so many milliseconds ago, shows this by now. */
        fun Message.isExpected(before: Message, elapsed: Long): Boolean {
            if (this !is Message.Player || before !is Message.Player) return this == before
            val moved = before.position + elapsed * before.speed / 10_000
            return copy(position = before.position) == before && abs(position - moved) <= CLOSE
        }
    }
}
