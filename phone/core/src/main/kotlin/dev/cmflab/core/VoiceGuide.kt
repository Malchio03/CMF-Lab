package dev.cmflab.core

/** Something to say on the way. */
sealed interface Announcement {
    /** [metres] is null if it is to be done now. [exit] is the one of a roundabout, or 0. */
    data class Next(val turn: Turn, val metres: Int?, val street: String, val exit: Int = 0) : Announcement
    data object OffRoute : Announcement
    data object NoRoute : Announcement
    data object Arrived : Announcement
}

/** Metres before a turn at which it is told again. They grow with the speed: somebody in a car has to change lanes. */
internal val Travel.soon: Double
    get() = when (this) {
        Travel.FOOT -> 40.0
        Travel.BIKE -> 120.0
        Travel.CAR -> 400.0
    }

/**
 * Decides when to speak on one trip. Each turn is told up to three times: when it becomes the next one, some time before
 * it, and when it is there. More would be noise, and the watch shows the rest.
 */
class VoiceGuide(travel: Travel) {
    private val soon = travel.soon
    private val now = when (travel) {
        Travel.FOOT -> 12.0
        Travel.BIKE -> 30.0
        Travel.CAR -> 60.0
    }

    private enum class Stage { NOTHING, FIRST, SOON, NOW }

    private var before = Progress.SEARCHING
    private var step: Step? = null
    private var stage = Stage.NOTHING
    private var saidAt = 0.0

    /** To be called after each position and each route. Null if there is nothing new to say. */
    fun next(progress: Progress, next: Pair<Step, Double>?): Announcement? {
        val changed = progress != before
        before = progress
        return when (progress) {
            Progress.UNDERWAY -> next?.let { (step, metres) -> turn(step, metres, again = changed) }
            Progress.OFF_ROUTE -> Announcement.OffRoute.takeIf { changed }
            Progress.FAILED -> Announcement.NoRoute.takeIf { changed }
            Progress.ARRIVED -> Announcement.Arrived.takeIf { changed }
            Progress.IDLE, Progress.SEARCHING -> null
        }
    }

    private fun turn(step: Step, metres: Double, again: Boolean): Announcement? {
        // Not equal but the same: two turns can look alike, and a new route has new ones.
        if (step !== this.step || again) {
            this.step = step
            stage = Stage.NOTHING
        }
        val reached = if (metres <= now) Stage.NOW else if (metres <= soon) Stage.SOON else Stage.FIRST
        if (reached <= stage) return null
        val repeats = reached == Stage.SOON && stage == Stage.FIRST && saidAt < soon * REPEAT
        stage = reached
        // straight on needs no words, the arrival has its own, and there are none for a turn that is not known
        if (repeats || step.turn == Turn.STRAIGHT || step.turn == Turn.UNKNOWN || (step.turn == Turn.ARRIVE && reached == Stage.NOW)) return null
        saidAt = metres
        return Announcement.Next(step.turn, if (reached == Stage.NOW) null else rounded(metres), step.street, step.exit)
    }

    /** Nobody measures 287 metres. */
    private fun rounded(metres: Double): Int {
        val unit = if (metres < 100) 10 else if (metres < 1000) 50 else 100
        return (Math.round(metres / unit) * unit).toInt()
    }

    private companion object {
        /** The second time is left out if the first was only just before it. */
        const val REPEAT = 1.5
    }
}
