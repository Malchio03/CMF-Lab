package dev.cmflab.core

import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** protocol/vectors.json, shared with the watch. */
val vectors by lazy { JSONObject(File(System.getProperty("cmflab.vectors")).readText()) }

fun JSONArray.objects(): List<JSONObject> = List(length(), ::getJSONObject).also { check(it.isNotEmpty()) }

fun JSONObject.bytes(name: String): ByteArray = getString(name).hexToByteArray()

/** The message a vector describes. */
fun JSONObject.message(): Message {
    fun <T : Enum<T>> oneOf(name: String, values: List<T>) = values.first { it.name == getString(name).uppercase() }
    return when (val kind = getString("kind")) {
        "sync" -> Message.Sync(oneOf("topic", Topic.entries), optInt("chat"), if (has("player")) oneOf("player", PlayerId.entries) else null, optInt("page", optInt("part")))
        "command" -> Message.Command(
            getInt("id"),
            when (getString("action")) {
                "reply" -> ReplyAction(getInt("chat"), getString("text"))
                "volume" -> VolumeAction(oneOf("player", PlayerId.entries), getInt("level"))
                "end_trip" -> EndTripAction
                else -> MusicAction(oneOf("player", PlayerId.entries), oneOf("action", Control.entries))
            },
        )
        "ping" -> Message.Ping
        "ack" -> Message.Ack(getInt("id"), oneOf("result", AckResult.entries))
        "pong" -> Message.Pong
        "player" -> Message.Player(
            oneOf("player", PlayerId.entries), oneOf("playback", Playback.entries), getString("title"), getString("artist"),
            getInt("volume").takeIf { it != 255 }, getInt("speed"), getInt("position"), getInt("duration"),
        )
        "no_chats" -> Message.NoChats
        "chat" -> Message.ChatLine(getInt("index"), getInt("count"), getInt("chat"), getString("name"), getString("preview"))
        "no_cover" -> Message.NoCover
        "cover" -> Message.CoverPart(getInt("number"), getInt("part"), getString("squares").chunked(2).map { it.toInt(16).toByte() })
        "chat_gone" -> Message.ChatGone(getInt("chat"))
        "chat_text" -> Message.ChatText(getInt("chat"), getInt("page"), getInt("pages"), getInt("part"), getInt("parts"), getString("text"))
        "replies" -> Message.Replies(getBoolean("open"), getJSONArray("texts").map { it as String })
        "directions" -> Message.Directions(
            oneOf("state", Progress.entries), oneOf("turn", Turn.entries), getInt("distance"), getLong("remaining"), getInt("minutes"),
            getString("street"),
        )
        "map" -> Message.MapPart(getInt("part"), getInt("parts"), getJSONArray("lines").map { line ->
            line as JSONObject
            MapLine(line.getBoolean("route"), line.getJSONArray("points").map { point ->
                point as JSONArray
                MapLine.Point(point.getInt(0), point.getInt(1))
            })
        })
        else -> error("unknown kind $kind")
    }
}
