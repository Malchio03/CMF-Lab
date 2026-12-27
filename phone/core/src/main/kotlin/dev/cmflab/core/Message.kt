package dev.cmflab.core

import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException

/** What the watch shows. MESSAGES is the list of chats, CHAT is one of them. */
enum class Topic(internal val code: Int) { NONE(0), MUSIC(1), MESSAGES(2), MAP(3), CHAT(4) }

enum class Playback(internal val code: Int) { NONE(0), PAUSED(1), PLAYING(2) }

enum class AckResult(internal val code: Int) { DONE(0), UNSUPPORTED(1), NO_TARGET(2), FAILED(3) }

/** What the user asked for on the watch. */
sealed interface Action

enum class MusicAction(internal val code: Int) : Action { PLAY(1), PAUSE(2), NEXT(3), PREVIOUS(4) }

/** An answer to a chat, with the text that the user read on the watch. */
data class ReplyAction(val chat: Int, val text: String) : Action

enum class Progress(internal val code: Int) { IDLE(0), SEARCHING(1), UNDERWAY(2), OFF_ROUTE(3), ARRIVED(4), FAILED(5) }

enum class Turn(internal val code: Int) {
    STRAIGHT(0), SLIGHT_LEFT(1), LEFT(2), SHARP_LEFT(3), SLIGHT_RIGHT(4), RIGHT(5), SHARP_RIGHT(6), U_TURN(7), ROUNDABOUT(8), ARRIVE(9)
}

/** A line on the watch, in units of two pixels from the user: x to the right, y downwards. */
data class MapLine(val route: Boolean, val points: List<Point>) {
    data class Point(val x: Int, val y: Int)
}

/** The messages of protocol/README.md. */
sealed interface Message {
    // watch to phone
    /** [chat] is the number of a chat, only with the topic CHAT. */
    data class Sync(val topic: Topic, val chat: Int = 0) : Message
    data class Command(val id: Int, val action: Action) : Message
    data object Ping : Message

    // phone to watch
    data class Ack(val id: Int, val result: AckResult) : Message
    data object Pong : Message
    data class Player(val playback: Playback, val title: String, val artist: String) : Message
    data object NoChats : Message
    data class ChatLine(val index: Int, val count: Int, val chat: Int, val name: String, val preview: String) : Message
    data class ChatGone(val chat: Int) : Message
    data class ChatText(val chat: Int, val part: Int, val parts: Int, val text: String) : Message
    data class Replies(val texts: List<String>) : Message
    data class Directions(
        val state: Progress, val turn: Turn = Turn.STRAIGHT, val distance: Int = 0, val remaining: Long = 0, val minutes: Int = 0,
        val street: String = "",
    ) : Message
    data class MapPart(val part: Int, val parts: Int, val lines: List<MapLine>) : Message

    /** Texts longer than the protocol allows are cut at a character boundary. */
    fun encode(): ByteArray = Writer().apply {
        when (val message = this@Message) {
            is Sync -> {
                byte(SYNC).byte(message.topic.code)
                if (message.topic == Topic.CHAT) id(message.chat)
            }
            is Command -> byte(COMMAND).id(message.id).action(message.action)
            Ping -> byte(PING)
            is Ack -> byte(ACK).id(message.id).byte(message.result.code)
            Pong -> byte(PONG)
            is Player -> byte(PLAYER).byte(message.playback.code).text(message.title, TITLE_MAX).text(message.artist, ARTIST_MAX)
            NoChats -> byte(CHAT).byte(0).byte(0)
            is ChatLine -> byte(CHAT).byte(message.index).byte(message.count).id(message.chat)
                .text(message.name, NAME_MAX).text(message.preview, PREVIEW_MAX)
            is ChatGone -> byte(CHAT_TEXT).id(message.chat).byte(0).byte(0)
            is ChatText -> byte(CHAT_TEXT).id(message.chat).byte(message.part).byte(message.parts).text(message.text, TEXT_MAX)
            is Replies -> {
                require(message.texts.size <= REPLIES_MAX && message.texts.none(String::isEmpty))
                byte(REPLIES).byte(message.texts.size)
                message.texts.forEach { text(it, REPLY_MAX) }
            }
            is Directions -> {
                byte(DIRECTIONS).byte(message.state.code).byte(message.turn.code)
                number(message.distance.toLong(), 2).number(message.remaining, 4).number(message.minutes.toLong(), 2)
                text(message.street, STREET_MAX)
            }
            is MapPart -> {
                byte(MAP).byte(message.part).byte(message.parts)
                message.lines.forEach(::line)
            }
        }
    }.bytes()

    companion object {
        const val TITLE_MAX = 60
        const val ARTIST_MAX = 40
        const val CHATS_MAX = 4
        const val NAME_MAX = 32
        const val PREVIEW_MAX = 64
        const val TEXT_MAX = 96
        const val PARTS_MAX = 2
        const val REPLIES_MAX = 4
        const val REPLY_MAX = 24
        const val STREET_MAX = 48
        const val MAP_PARTS_MAX = 3
        const val LINES_MAX = Wire.MAX_PLAIN - 3
        const val LINE_POINTS_MAX = 127

        private const val SYNC = 0x01
        private const val COMMAND = 0x02
        private const val PING = 0x03
        private const val ACK = 0x81
        private const val PONG = 0x82
        private const val PLAYER = 0x83
        private const val CHAT = 0x84
        private const val CHAT_TEXT = 0x85
        private const val REPLIES = 0x86
        private const val DIRECTIONS = 0x87
        private const val MAP = 0x88

        /** Throws [DecodeException] for anything that is not exactly one valid message. */
        fun decode(bytes: ByteArray): Message {
            val reader = Reader(bytes)
            val message = when (reader.byte()) {
                SYNC -> {
                    val topic = reader.oneOf(Topic.entries, Topic::code)
                    Sync(topic, if (topic == Topic.CHAT) reader.id() else 0)
                }
                COMMAND -> Command(reader.id(), reader.action())
                PING -> Ping
                ACK -> Ack(reader.id(), reader.oneOf(AckResult.entries, AckResult::code))
                PONG -> Pong
                PLAYER -> Player(
                    reader.oneOf(Playback.entries, Playback::code), reader.text(TITLE_MAX), reader.text(ARTIST_MAX),
                )
                CHAT -> {
                    val (index, count) = reader.place(CHATS_MAX)
                    if (count == 0) NoChats else ChatLine(index, count, reader.id(), reader.text(NAME_MAX), reader.text(PREVIEW_MAX))
                }
                CHAT_TEXT -> {
                    val chat = reader.id()
                    val (part, parts) = reader.place(PARTS_MAX)
                    if (parts == 0) ChatGone(chat) else ChatText(chat, part, parts, reader.text(TEXT_MAX))
                }
                DIRECTIONS -> Directions(
                    reader.oneOf(Progress.entries, Progress::code), reader.oneOf(Turn.entries, Turn::code),
                    reader.number(2).toInt(), reader.number(4), reader.number(2).toInt(), reader.text(STREET_MAX),
                )
                MAP -> {
                    val (part, parts) = reader.place(MAP_PARTS_MAX)
                    MapPart(part, parts, if (parts == 0) emptyList() else reader.lines())
                }
                REPLIES -> Replies(List(reader.count(REPLIES_MAX)) { reader.reply() })
                else -> throw DecodeException(DecodeError.UNKNOWN_KIND)
            }
            reader.end()
            return message
        }
    }
}

private const val REPLY = 5
private const val ROUTE = 0x80

enum class DecodeError { UNKNOWN_KIND, BAD_ID, BAD_LENGTH, BAD_VALUE, BAD_TEXT }

class DecodeException(val error: DecodeError) : Exception(error.name)

/** The longest beginning that takes at most [max] bytes of UTF-8. */
internal fun String.cutToBytes(max: Int): String {
    val bytes = encodeToByteArray()
    if (bytes.size <= max) return this
    var size = max
    // 10xxxxxx continues a character: step back to where it starts
    while (size > 0 && bytes[size].toInt() and 0xC0 == 0x80) size--
    return bytes.decodeToString(0, size)
}

private class Writer {
    private val out = ByteArrayOutputStream()

    fun byte(value: Int) = apply { out.write(value) }

    fun id(value: Int) = apply {
        require(value in 1..0xFFFF) { "no command has the id $value" }
        byte(value).byte(value shr 8)
    }

    fun number(value: Long, size: Int) = apply {
        val most = (1L shl 8 * size) - 1
        repeat(size) { byte((value.coerceIn(0, most) shr 8 * it).toInt()) }
    }

    fun line(line: MapLine) {
        require(line.points.size in 2..Message.LINE_POINTS_MAX) { "a line of ${line.points.size} points" }
        byte(line.points.size or if (line.route) ROUTE else 0)
        line.points.forEach { byte(it.x).byte(it.y) }
    }

    fun action(action: Action) = apply {
        when (action) {
            is MusicAction -> byte(action.code)
            is ReplyAction -> byte(REPLY).id(action.chat).text(action.text, Message.REPLY_MAX)
        }
    }

    fun text(text: String, max: Int) = apply {
        val bytes = text.cutToBytes(max).encodeToByteArray()
        byte(bytes.size)
        out.write(bytes)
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

    fun action(): Action {
        val code = byte()
        if (code == REPLY) return ReplyAction(id(), reply())
        return MusicAction.entries.find { it.code == code } ?: fail(DecodeError.BAD_VALUE)
    }

    fun number(size: Int): Long = (0 until size).sumOf { byte().toLong() shl 8 * it }

    /** Lines up to the end of the message, and at least one. */
    fun lines(): List<MapLine> = buildList {
        do {
            val head = byte()
            val points = head and ROUTE.inv()
            if (points < 2) fail(DecodeError.BAD_VALUE)
            val pairs = this@Reader.take(2 * points)
            add(MapLine(head and ROUTE != 0, List(points) { MapLine.Point(pairs.get().toInt(), pairs.get().toInt()) }))
        } while (at < bytes.size)
    }

    fun reply(): String = text(Message.REPLY_MAX).ifEmpty { fail(DecodeError.BAD_LENGTH) }

    fun count(max: Int): Int = byte().also { if (it > max) fail(DecodeError.BAD_VALUE) }

    /** An index and the number of things it counts, which may be none. */
    fun place(max: Int): Pair<Int, Int> {
        val index = byte()
        val count = count(max)
        return if (index < count || index == 0 && count == 0) index to count else fail(DecodeError.BAD_VALUE)
    }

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
