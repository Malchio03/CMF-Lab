package dev.cmflab.core

import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException

/** What the watch shows. MESSAGES is the list of chats, CHAT is one of them. COVER is the picture of what a player plays. */
enum class Topic(internal val code: Int) { NONE(0), MUSIC(1), MESSAGES(2), MAP(3), CHAT(4), COVER(5) }

enum class Playback(internal val code: Int) { NONE(0), PAUSED(1), PLAYING(2) }

enum class AckResult(internal val code: Int) { DONE(0), UNSUPPORTED(1), NO_TARGET(2), FAILED(3) }

/** What the user asked for on the watch. */
sealed interface Action

/** The players that the watch knows. */
enum class PlayerId(internal val code: Int) { SPOTIFY(1), METROLIST(2) }

enum class Control(internal val code: Int) { PLAY(1), PAUSE(2), NEXT(3), PREVIOUS(4) }

data class MusicAction(val player: PlayerId, val control: Control) : Action

/** [level] is from 0 to 100. */
data class VolumeAction(val player: PlayerId, val level: Int) : Action

/** An answer to a chat, with the text that the user read on the watch. */
data class ReplyAction(val chat: Int, val text: String) : Action

data object EndTripAction : Action

enum class Progress(internal val code: Int) { IDLE(0), SEARCHING(1), UNDERWAY(2), OFF_ROUTE(3), ARRIVED(4), FAILED(5) }

enum class Turn(internal val code: Int) {
    STRAIGHT(0), SLIGHT_LEFT(1), LEFT(2), SHARP_LEFT(3), SLIGHT_RIGHT(4), RIGHT(5), SHARP_RIGHT(6), U_TURN(7), ROUNDABOUT(8), ARRIVE(9),
    /** The phone does not know it; the street then has all there is to say. */
    UNKNOWN(10),
}

/** A line on the watch, in units of two pixels from the user: x to the right, y downwards. */
data class MapLine(val route: Boolean, val points: List<Point>) {
    data class Point(val x: Int, val y: Int)
}

/** The messages of protocol/README.md. */
sealed interface Message {
    // watch to phone
    /**
     * [player] is only there with the topics MUSIC and COVER, [chat], the number of a chat, with CHAT, and [page] with
     * MESSAGES, CHAT and COVER, where it is the first part of the picture that the watch wants.
     */
    data class Sync(val topic: Topic, val chat: Int = 0, val player: PlayerId? = null, val page: Int = 0) : Message
    data class Command(val id: Int, val action: Action) : Message
    data object Ping : Message

    // phone to watch
    data class Ack(val id: Int, val result: AckResult) : Message
    data object Pong : Message
    /**
     * [volume] is from 0 to 100, or null if it cannot be changed. The watch moves [position] on by itself, [speed]
     * tenths of a second in a second. Both times are seconds; a [duration] of 0 is unknown.
     */
    data class Player(
        val player: PlayerId, val playback: Playback, val title: String = "", val artist: String = "",
        val volume: Int? = null, val speed: Int = 0, val position: Int = 0, val duration: Int = 0,
    ) : Message
    data object NoChats : Message
    data class ChatLine(val index: Int, val count: Int, val chat: Int, val name: String, val preview: String) : Message
    data class ChatGone(val chat: Int) : Message
    /** Page 0 has the newest messages. */
    data class ChatText(val chat: Int, val page: Int, val pages: Int, val part: Int, val parts: Int, val text: String) : Message
    /** The answers to choose from; [open] is false for a chat that takes none at all. */
    data class Replies(val open: Boolean, val texts: List<String>) : Message
    /** A [distance] of 0 is "here", or unknown; [minutes] can be [MINUTES_UNKNOWN]. */
    data class Directions(
        val state: Progress, val turn: Turn = Turn.STRAIGHT, val distance: Int = 0, val remaining: Long = 0, val minutes: Int = 0,
        val street: String = "",
    ) : Message
    data class MapPart(val part: Int, val parts: Int, val lines: List<MapLine>) : Message
    data object NoCover : Message
    /** See [Cover]. */
    data class CoverPart(val number: Int, val part: Int, val squares: List<Byte>) : Message

    /** Texts longer than the protocol allows are cut at a character boundary. */
    fun encode(): ByteArray = Writer().apply {
        when (val message = this@Message) {
            is Sync -> {
                byte(SYNC).byte(message.topic.code)
                if (message.topic == Topic.MUSIC || message.topic == Topic.COVER) byte(requireNotNull(message.player).code)
                if (message.topic == Topic.CHAT) id(message.chat)
                if (message.topic == Topic.CHAT || message.topic == Topic.MESSAGES || message.topic == Topic.COVER) byte(message.page)
            }
            is Command -> byte(COMMAND).id(message.id).action(message.action)
            Ping -> byte(PING)
            is Ack -> byte(ACK).id(message.id).byte(message.result.code)
            Pong -> byte(PONG)
            is Player -> {
                byte(PLAYER).byte(message.player.code).byte(message.playback.code).byte(message.volume ?: VOLUME_FIXED)
                number(message.speed.toLong(), 1).number(message.position.toLong(), 2).number(message.duration.toLong(), 2)
                text(message.title, TITLE_MAX).text(message.artist, ARTIST_MAX)
            }
            NoChats -> byte(CHAT).byte(0).byte(0)
            is ChatLine -> byte(CHAT).byte(message.index).byte(message.count).id(message.chat)
                .text(message.name, NAME_MAX).text(message.preview, PREVIEW_MAX)
            is ChatGone -> byte(CHAT_TEXT).id(message.chat).byte(0).byte(0)
            is ChatText -> byte(CHAT_TEXT).id(message.chat).byte(message.page).byte(message.pages).byte(message.part).byte(message.parts).text(message.text, TEXT_MAX)
            is Replies -> {
                require(message.texts.size <= REPLIES_MAX && message.texts.none(String::isEmpty))
                require(message.open || message.texts.isEmpty())
                byte(REPLIES).byte(if (message.open) 1 else 0).byte(message.texts.size)
                message.texts.forEach { text(it, QUICK_REPLY_MAX) }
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
            NoCover -> byte(COVER).byte(0).byte(0)
            is CoverPart -> {
                require(message.squares.size == Cover.PART_BYTES)
                byte(COVER).byte(message.part).byte(Cover.PARTS).number(message.number.toLong(), 2)
                message.squares.forEach { byte(it.toInt()) }
            }
        }
    }.bytes()

    companion object {
        const val TITLE_MAX = 56
        const val ARTIST_MAX = 37
        const val CHATS_MAX = 40
        const val CHATS_ON_PAGE = 4
        const val NAME_MAX = 32
        const val PREVIEW_MAX = 64
        const val TEXT_MAX = 96
        const val PAGES_MAX = 16
        const val PARTS_MAX = 2
        const val REPLIES_MAX = 4
        /** A reply, typed or chosen, and one of those to choose from. */
        const val REPLY_MAX = 96
        const val QUICK_REPLY_MAX = 24
        const val STREET_MAX = 48
        const val MAP_PARTS_MAX = 3
        const val MINUTES_UNKNOWN = 0xFFFF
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
        private const val COVER = 0x89

        /** Throws [DecodeException] for anything that is not exactly one valid message. */
        fun decode(bytes: ByteArray): Message {
            val reader = Reader(bytes)
            val message = when (reader.byte()) {
                SYNC -> {
                    val topic = reader.oneOf(Topic.entries, Topic::code)
                    when (topic) {
                        Topic.MUSIC -> Sync(topic, player = reader.player())
                        Topic.COVER -> Sync(topic, player = reader.player(), page = reader.byte())
                        Topic.MESSAGES -> Sync(topic, page = reader.byte())
                        Topic.CHAT -> Sync(topic, reader.id(), page = reader.byte())
                        else -> Sync(topic)
                    }
                }
                COMMAND -> Command(reader.id(), reader.action())
                PING -> Ping
                ACK -> Ack(reader.id(), reader.oneOf(AckResult.entries, AckResult::code))
                PONG -> Pong
                PLAYER -> {
                    val (player, playback) = reader.player() to reader.oneOf(Playback.entries, Playback::code)
                    val (volume, speed) = reader.volumeOrFixed() to reader.byte()
                    val (position, duration) = reader.number(2).toInt() to reader.number(2).toInt()
                    Player(player, playback, reader.text(TITLE_MAX), reader.text(ARTIST_MAX), volume, speed, position, duration)
                }
                CHAT -> {
                    val (index, count) = reader.place(CHATS_MAX)
                    if (count == 0) NoChats else ChatLine(index, count, reader.id(), reader.text(NAME_MAX), reader.text(PREVIEW_MAX))
                }
                CHAT_TEXT -> {
                    val chat = reader.id()
                    val (page, pages) = reader.place(PAGES_MAX)
                    if (pages == 0) {
                        ChatGone(chat)
                    } else {
                        val (part, parts) = reader.place(PARTS_MAX)
                        if (parts == 0) throw DecodeException(DecodeError.BAD_VALUE)
                        ChatText(chat, page, pages, part, parts, reader.text(TEXT_MAX))
                    }
                }
                DIRECTIONS -> Directions(
                    reader.oneOf(Progress.entries, Progress::code), reader.oneOf(Turn.entries, Turn::code),
                    reader.number(2).toInt(), reader.number(4), reader.number(2).toInt(), reader.text(STREET_MAX),
                )
                MAP -> {
                    val (part, parts) = reader.place(MAP_PARTS_MAX)
                    MapPart(part, parts, if (parts == 0) emptyList() else reader.lines())
                }
                COVER -> {
                    val (part, parts) = reader.place(Cover.PARTS)
                    when (parts) {
                        0 -> NoCover
                        Cover.PARTS -> CoverPart(reader.number(2).toInt(), part, List(Cover.PART_BYTES) { reader.byte().toByte() })
                        else -> throw DecodeException(DecodeError.BAD_VALUE)
                    }
                }
                REPLIES -> {
                    val open = reader.count(1) == 1
                    Replies(open, List(reader.count(if (open) REPLIES_MAX else 0)) { reader.reply(QUICK_REPLY_MAX) })
                }
                else -> throw DecodeException(DecodeError.UNKNOWN_KIND)
            }
            reader.end()
            return message
        }
    }
}

private const val REPLY = 5
private const val VOLUME = 6
private const val END_TRIP = 7
private const val VOLUME_FIXED = 0xFF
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
            is MusicAction -> byte(action.control.code).byte(action.player.code)
            is VolumeAction -> byte(VOLUME).byte(action.player.code).byte(action.level)
            EndTripAction -> byte(END_TRIP)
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
        return when (val code = byte()) {
            REPLY -> ReplyAction(id(), reply(Message.REPLY_MAX))
            VOLUME -> VolumeAction(player(), volume(byte()))
            END_TRIP -> EndTripAction
            else -> {
                val control = Control.entries.find { it.code == code } ?: fail(DecodeError.BAD_VALUE)
                MusicAction(player(), control)
            }
        }
    }

    fun player(): PlayerId = oneOf(PlayerId.entries, PlayerId::code)

    fun volumeOrFixed(): Int? = byte().let { if (it == VOLUME_FIXED) null else volume(it) }

    private fun volume(level: Int): Int = if (level > 100) fail(DecodeError.BAD_VALUE) else level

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

    fun reply(max: Int): String = text(max).ifEmpty { fail(DecodeError.BAD_LENGTH) }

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
