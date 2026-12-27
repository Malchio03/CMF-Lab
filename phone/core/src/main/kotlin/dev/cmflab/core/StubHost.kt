package dev.cmflab.core

/** Where [StubHost] wants bytes written. */
enum class Port { SHELL, COMMAND }

/** What the owner of a [StubHost] has to do next. */
sealed interface HostStep {
    class Write(val port: Port, val bytes: ByteArray) : HostStep
    /** The key to keep for next time. Anyone nearby can ask the watch for it, but it is still personal data. */
    class LearnedKey(val key: ByteArray) : HostStep
    /** An app message arrived. */
    class Received(val message: ByteArray) : HostStep
    data object Ready : HostStep
    /** The watch does not answer as the SDK's firmware does. */
    data object Unsupported : HostStep
}

/**
 * Carries app messages over the SDK firmware's channel: gets its key, registers, sends one message at a time and waits
 * for the watch to say that it reached the app. It decides and does not touch Bluetooth. Not thread-safe.
 *
 * Trying a message again here is not a retry in the sense of the protocol: FULL and PAUSED mean that the app has not
 * received it.
 */
class StubHost(private var key: ByteArray?) {
    private enum class State { IDLE, ASKING, REGISTERING, READY, FAILED }

    private class Waiting(val message: ByteArray, val since: Long)

    private var state = State.IDLE
    private var envelope: StubEnvelope? = null
    private val reassembler = StubReassembler()
    private val shell = StringBuilder()
    private val queue = ArrayDeque<Waiting>()
    /** Written, and not answered yet. It is not in the queue any more. */
    private var inFlight: Waiting? = null
    private var slot = ANY_SLOT
    private var deadline = Long.MAX_VALUE

    /** The link is up and notifications are on. */
    fun connected(now: Long): List<HostStep> {
        reset()
        return if (key != null) register(now) else askForKey(now)
    }

    fun disconnected() = reset()

    fun shellNotified(bytes: ByteArray, now: Long): List<HostStep> {
        if (state != State.ASKING) return emptyList()
        shell.append(bytes.decodeToString())
        val secret = SECRET.find(shell)?.groupValues?.get(1)?.hexToByteArray() ?: return emptyList()
        key = secret
        return listOf(HostStep.LearnedKey(secret)) + register(now)
    }

    fun commandNotified(bytes: ByteArray, now: Long): List<HostStep> =
        reassembler.feed(bytes).mapNotNull { envelope?.open(it) }.flatMap { frame ->
            when (frame.opcode) {
                PING or REPLY if state == State.REGISTERING -> {
                    state = State.READY
                    deadline = Long.MAX_VALUE
                    listOf(HostStep.Ready) + next(now)
                }
                MESSAGE or REPLY if inFlight != null -> delivered(frame.plain.firstOrNull(), now)
                EVENT if frame.plain.size > 2 -> {
                    val message = frame.plain.copyOfRange(2, frame.plain.size)
                    // answer the slot that speaks our protocol, not whatever runs later
                    if (message[0] == 'C'.code.toByte() && message.getOrNull(1) == 'L'.code.toByte()) slot = frame.plain[1]
                    listOf(HostStep.Received(message))
                }
                else -> emptyList()
            }
        }

    /** Queues app messages. The oldest are dropped if the watch does not take them for long. */
    fun send(messages: List<ByteArray>, now: Long): List<HostStep> {
        if (state != State.READY) return emptyList()
        messages.forEach { queue += Waiting(it, now) }
        while (queue.size > MAX_QUEUE) queue.removeFirst()
        return next(now)
    }

    /** To be called when [wakeAt] has come. */
    fun tick(now: Long): List<HostStep> {
        if (now < deadline) return emptyList()
        deadline = Long.MAX_VALUE
        return when (state) {
            State.REGISTERING if key != null && !askedNow -> askForKey(now) // the stored key may be an old one
            State.REGISTERING, State.ASKING -> {
                state = State.FAILED
                listOf(HostStep.Unsupported)
            }
            State.READY -> {
                inFlight = null // no reply: it may have arrived, so it is not sent again
                next(now)
            }
            State.IDLE, State.FAILED -> emptyList()
        }
    }

    /** When [tick] has to be called; `Long.MAX_VALUE` for never. */
    val wakeAt get() = deadline

    private var askedNow = false

    private fun askForKey(now: Long): List<HostStep> {
        state = State.ASKING
        askedNow = true
        shell.clear()
        deadline = now + ANSWER_MS
        return listOf(HostStep.Write(Port.SHELL, "AT GETSECRET\r\n".encodeToByteArray()))
    }

    private fun register(now: Long): List<HostStep> {
        val envelope = StubEnvelope(checkNotNull(key))
        this.envelope = envelope
        state = State.REGISTERING
        deadline = now + ANSWER_MS
        return listOf(HostStep.Write(Port.COMMAND, envelope.seal(PING, byteArrayOf(0))))
    }

    private fun next(now: Long): List<HostStep> {
        if (inFlight != null) return emptyList()
        while (queue.firstOrNull()?.let { now - it.since > GIVE_UP_MS } == true) queue.removeFirst()
        val first = queue.removeFirstOrNull() ?: return emptyList()
        inFlight = first
        deadline = now + ANSWER_MS
        val frame = checkNotNull(envelope).seal(MESSAGE, byteArrayOf(slot) + first.message)
        return listOf(HostStep.Write(Port.COMMAND, frame))
    }

    private fun delivered(status: Byte?, now: Long): List<HostStep> {
        val message = checkNotNull(inFlight)
        inFlight = null
        deadline = Long.MAX_VALUE
        when (status?.toInt()) {
            FULL, PAUSED -> {
                queue.addFirst(message)
                deadline = now + RETRY_MS
                return emptyList()
            }
            NO_APP -> queue.clear() // closed: it will ask again when it opens
        }
        return next(now)
    }

    private fun reset() {
        state = State.IDLE
        askedNow = false
        envelope = null
        reassembler.clear()
        queue.clear()
        inFlight = null
        slot = ANY_SLOT
        deadline = Long.MAX_VALUE
    }

    internal companion object {
        const val MESSAGE = 0x90A5
        const val PING = 0x90A7
        const val EVENT = 0xB0A6
        const val REPLY = 0xA000
        const val NO_APP = 7
        const val FULL = 8
        const val PAUSED = 9
        const val ANSWER_MS = 3000L
        const val RETRY_MS = 200L
        /** The watch gives a session up after 4 s without an answer, so older messages are useless. */
        const val GIVE_UP_MS = 4000L
        const val MAX_QUEUE = 48
        private const val ANY_SLOT = 0xFF.toByte()
        private val SECRET = Regex("GETSECRET:([0-9a-fA-F]{32})")
    }
}
