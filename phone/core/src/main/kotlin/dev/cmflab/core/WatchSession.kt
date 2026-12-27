package dev.cmflab.core

import java.security.SecureRandom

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
 * [remember] must have stored the id when it returns. Otherwise a recorded HELLO could be used again after a restart.
 */
class WatchSession(
    private val pairing: Pairing,
    private val features: List<Feature>,
    private val random: SecureRandom = SecureRandom(),
    private val remember: (HelloId) -> Unit,
) {
    private var lastHello = pairing.lastHello
    private var current: Channel? = null
    /** Opened by a HELLO, and unproven until the watch uses it: until then a repeated HELLO could be behind it. */
    private var pending: Channel? = null

    /** What the watch shows. */
    private var shown = NOTHING

    /** What the watch was told last about it. */
    private var told = emptyList<Message>()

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
     * reports many changes that nobody sees, such as the position in a track: those cost no radio time.
     */
    fun changed(): List<ByteArray> {
        if (shown == NOTHING) return emptyList()
        val before = told
        return state().takeIf { it != before }?.let(::seal).orEmpty()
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
        Message.Ping -> listOf(Message.Pong)
        is Message.Sync -> {
            shown = message
            state()
        }
        is Message.Command -> {
            val result = features.firstNotNullOfOrNull { it.run(message.action) } ?: AckResult.UNSUPPORTED
            listOf(Message.Ack(message.id, result)) + state()
        }
        else -> emptyList() // ours, not the watch's
    }

    private fun state(): List<Message> =
        (features.firstNotNullOfOrNull { it.state(shown) } ?: listOf(Message.Pong)).also { told = it }

    private fun seal(messages: List<Message>): List<ByteArray> {
        val channel = current ?: return emptyList()
        return messages.map { channel.seal(it.encode()) ?: return emptyList() }
    }

    private companion object {
        val NOTHING = Message.Sync(Topic.NONE)
    }
}
