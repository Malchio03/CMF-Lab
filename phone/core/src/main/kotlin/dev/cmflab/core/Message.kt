package dev.cmflab.core

import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException

enum class Topic(internal val code: Int) { NONE(0), MUSIC(1), MESSAGES(2), MAP(3) }

enum class Playback(internal val code: Int) { NONE(0), PAUSED(1), PLAYING(2) }

enum class AckResult(internal val code: Int) { DONE(0), UNSUPPORTED(1), NO_TARGET(2), FAILED(3) }

/** What the user asked for on the watch. */
sealed interface Action

enum class MusicAction(internal val code: Int) : Action { PLAY(1), PAUSE(2), NEXT(3), PREVIOUS(4) }

/** The messages of protocol/README.md. */
sealed interface Message {
    // watch to phone
    data class Sync(val topic: Topic) : Message
    data class Command(val id: Int, val action: Action) : Message
    data object Ping : Message

    // phone to watch
    data class Ack(val id: Int, val result: AckResult) : Message
    data object Pong : Message
    data class Player(val playback: Playback, val title: String, val artist: String) : Message

    /** Texts longer than the protocol allows are cut at a character boundary. */
    fun encode(): ByteArray = Writer().apply {
        when (val message = this@Message) {
            is Sync -> byte(SYNC).byte(message.topic.code)
            is Command -> byte(COMMAND).id(message.id).action(message.action)
            Ping -> byte(PING)
            is Ack -> byte(ACK).id(message.id).byte(message.result.code)
            Pong -> byte(PONG)
            is Player -> byte(PLAYER).byte(message.playback.code).text(message.title, TITLE_MAX).text(message.artist, ARTIST_MAX)
        }
    }.bytes()

    companion object {
        const val TITLE_MAX = 60
        const val ARTIST_MAX = 40

        private const val SYNC = 0x01
        private const val COMMAND = 0x02
        private const val PING = 0x03
        private const val ACK = 0x81
        private const val PONG = 0x82
        private const val PLAYER = 0x83

        /** Throws [DecodeException] for anything that is not exactly one valid message. */
        fun decode(bytes: ByteArray): Message {
            val reader = Reader(bytes)
            val message = when (reader.byte()) {
                SYNC -> Sync(reader.oneOf(Topic.entries, Topic::code))
                COMMAND -> Command(reader.id(), reader.action())
                PING -> Ping
                ACK -> Ack(reader.id(), reader.oneOf(AckResult.entries, AckResult::code))
                PONG -> Pong
                PLAYER -> Player(
                    reader.oneOf(Playback.entries, Playback::code), reader.text(TITLE_MAX), reader.text(ARTIST_MAX),
                )
                else -> throw DecodeException(DecodeError.UNKNOWN_KIND)
            }
            reader.end()
            return message
        }
    }
}

enum class DecodeError { UNKNOWN_KIND, BAD_ID, BAD_LENGTH, BAD_VALUE, BAD_TEXT }

class DecodeException(val error: DecodeError) : Exception(error.name)

private class Writer {
    private val out = ByteArrayOutputStream()

    fun byte(value: Int) = apply { out.write(value) }

    fun id(value: Int) = apply {
        require(value in 1..0xFFFF) { "no command has the id $value" }
        byte(value).byte(value shr 8)
    }

    fun action(action: Action) = apply {
        when (action) {
            is MusicAction -> byte(action.code)
        }
    }

    fun text(text: String, max: Int) = apply {
        val bytes = text.encodeToByteArray()
        var size = minOf(bytes.size, max)
        // 10xxxxxx continues a character: step back to where it starts
        while (size < bytes.size && size > 0 && bytes[size].toInt() and 0xC0 == 0x80) size--
        byte(size)
        out.write(bytes, 0, size)
    }

    fun bytes(): ByteArray = out.toByteArray()
}

/** Takes fields off the front of a message; running past the end is BAD_LENGTH. */
private class Reader(private val bytes: ByteArray) {
    private var at = 0

    private fun take(count: Int): ByteBuffer {
        if (count > bytes.size - at) fail(DecodeError.BAD_LENGTH)
        return ByteBuffer.wrap(bytes, at, count).also { at += count }
    }

    fun byte() = take(1).get().toInt() and 0xFF

    fun id(): Int {
        val pair = take(2)
        val id = (pair.get().toInt() and 0xFF) or ((pair.get().toInt() and 0xFF) shl 8)
        return if (id == 0) fail(DecodeError.BAD_ID) else id
    }

    fun action(): Action = oneOf(MusicAction.entries, MusicAction::code)

    fun text(max: Int): String {
        val size = byte()
        if (size > max) fail(DecodeError.BAD_LENGTH)
        // unlike String(bytes), a new decoder refuses invalid UTF-8 instead of replacing it
        return try {
            Charsets.UTF_8.newDecoder().decode(take(size)).toString()
        } catch (_: CharacterCodingException) {
            fail(DecodeError.BAD_TEXT)
        }
    }

    fun <T> oneOf(values: List<T>, code: (T) -> Int): T {
        val byte = byte()
        return values.find { code(it) == byte } ?: fail(DecodeError.BAD_VALUE)
    }

    fun end() {
        if (at != bytes.size) fail(DecodeError.BAD_LENGTH)
    }

    private fun fail(error: DecodeError): Nothing = throw DecodeException(error)
}
