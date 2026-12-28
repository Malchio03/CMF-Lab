package dev.cmflab.core

import java.time.LocalTime
import java.time.temporal.ChronoUnit
import kotlin.math.roundToInt

/**
 * What another navigation app says about the way: only what its notification shows, so there is no map.
 *
 * [words] is the street if the [turn] is known, and else the whole instruction. [metres] is null if the app does not say how far.
 */
data class Guidance(val turn: Turn, val metres: Int?, val words: String, val arrival: LocalTime?, val remaining: Long)

/**
 * Reads the notification of Google Maps. Its form is not documented and can change with any update. What is not understood
 * is passed on in the app's own words, without a sign: a wrong arrow is worse than none.
 *
 * Seen in 26.50: title "90 m · Turn left onto First Street", also without the distance, and below it "Arrive 12:35 PM".
 * Seen in 26.14: title "90 m", text "First Street", and below it "14 min · 1.0 km · 12:11 PM ETA".
 */
object GoogleMaps {
    private val DISTANCE = Regex("""^(\d[\d.,]*) ?(km|m|ft|mi|yd)(?: · (.*))?$""")
    private val TIME = Regex("""\b(\d{1,2}):(\d{2})(?: ?([AaPp])\.?[Mm]\b)?""")

    /** At the beginning only: a street can be called anything. The Italian ones are not confirmed by the app itself. */
    private val TURNS = listOf(
        """slight left|keep left|(svolta|gira) leggermente a sinistra|(mantieni|tieni) la sinistra""" to Turn.SLIGHT_LEFT,
        """slight right|keep right|(svolta|gira) leggermente a destra|(mantieni|tieni) la destra""" to Turn.SLIGHT_RIGHT,
        """(turn )?sharp left""" to Turn.SHARP_LEFT,
        """(turn )?sharp right""" to Turn.SHARP_RIGHT,
        """turn left|(svolta|gira) a sinistra""" to Turn.LEFT,
        """turn right|(svolta|gira) a destra""" to Turn.RIGHT,
        """make a u-turn|fai inversione|(fai|effettua) un'inversione""" to Turn.U_TURN,
        """at the roundabout|enter the roundabout|alla rotonda""" to Turn.ROUNDABOUT,
        """continue|head|go straight|continua|prosegui|procedi""" to Turn.STRAIGHT,
    ).map { (words, turn) -> Regex("^($words)\\b", RegexOption.IGNORE_CASE) to turn }
    private val BEFORE_STREET = Regex(""" (onto|to stay on|towards?|su|per rimanere su|verso|in direzione) """)

    /** [done] and [whole] are metres on the notification's progress bar, or 0. Null if the notification says nothing. */
    fun read(title: String?, text: String?, subText: String?, done: Int, whole: Int): Guidance? {
        val (head, body) = plain(title) to plain(text)
        val distance = DISTANCE.find(head)
        val words = when {
            distance == null -> head.ifEmpty { body }
            else -> distance.groupValues[3].ifEmpty { body }
        }
        if (words.isEmpty()) return null
        val turn = TURNS.firstOrNull { (start, _) -> start.containsMatchIn(words) }?.second ?: Turn.UNKNOWN
        // which exit of a roundabout is only in the words
        val street = if (turn == Turn.UNKNOWN || turn == Turn.ROUNDABOUT) null else BEFORE_STREET.find(words)
        return Guidance(
            turn, distance?.let { metres(it.groupValues[1], it.groupValues[2]) },
            street?.let { words.substring(it.range.last + 1) } ?: words,
            time(plain(subText)), (whole - done).coerceAtLeast(0).toLong(),
        )
    }

    /** Google puts spaces that do not break between a number and its unit. */
    private fun plain(text: String?) = text.orEmpty().replace('\u00A0', ' ').replace('\u202F', ' ').trim()

    private fun metres(number: String, unit: String): Int? {
        // nobody tells tenths of a metre or a foot, so there the separator is for thousands
        val value = if (unit == "km" || unit == "mi") number.replace(',', '.') else number.filter(Char::isDigit)
        val size = when (unit) { "km" -> 1000.0; "mi" -> 1609.344; "yd" -> 0.9144; "ft" -> 0.3048; else -> 1.0 }
        return value.toDoubleOrNull()?.let { (it * size).coerceAtMost(1e6).roundToInt() }
    }

    private fun time(text: String): LocalTime? {
        val (hour, minute, half) = TIME.find(text)?.destructured ?: return null
        val hours = when (half.lowercase()) { "a" -> hour.toInt() % 12; "p" -> hour.toInt() % 12 + 12; else -> hour.toInt() }
        return if (hours < 24 && minute.toInt() < 60) LocalTime.of(hours, minute.toInt()) else null
    }
}

/** The map screen while another app shows the way. It comes before [NavigationFeature], which has the screen otherwise. */
class GuidanceFeature(private val now: () -> LocalTime = LocalTime::now, private val onChange: () -> Unit) : Feature {
    private var guidance: Guidance? = null
    private var end: (() -> AckResult)? = null

    /** Null when the other app has stopped. [end] stops it, if it has a button for that. */
    fun show(guidance: Guidance?, end: (() -> AckResult)? = null) {
        val changed = guidance != this.guidance
        this.guidance = guidance
        this.end = end
        if (changed) onChange()
    }

    override fun run(action: Action): AckResult? {
        if (action != EndTripAction || guidance == null) return null
        return end?.invoke() ?: AckResult.FAILED
    }

    override fun state(shown: Message.Sync): List<Message>? {
        if (shown.topic != Topic.MAP) return null
        val (turn, metres, words, arrival, remaining) = guidance ?: return null
        val directions = Message.Directions(Progress.UNDERWAY, turn, metres ?: 0, remaining, minutes(arrival), words)
        return listOf(directions, Message.MapPart(0, 0, emptyList()))
    }

    private fun minutes(arrival: LocalTime?): Int {
        if (arrival == null) return Message.MINUTES_UNKNOWN
        val minutes = Math.floorMod(ChronoUnit.MINUTES.between(now().truncatedTo(ChronoUnit.MINUTES), arrival), DAY)
        return if (minutes > DAY - LATE) 0 else minutes
    }

    private companion object {
        const val DAY = 24 * 60

        /** Minutes for which a time in the past is an arrival that was due, and not one tomorrow. */
        const val LATE = 30
    }
}
