package dev.cmflab.core

/** Gets maps and routes. The answers come later, on the thread that asked; null if there is none. */
interface MapSource {
    fun route(from: Place, to: Place, travel: Travel, done: (Route?) -> Unit)
    fun streets(area: Area, travel: Travel, done: (List<Street>?) -> Unit)
}

/** The map screen: takes the user to a destination, and has what is to be said on the way. Times are milliseconds of any clock that does not jump. */
class NavigationFeature(private val source: MapSource, private val say: (Announcement) -> Unit = {}, private val onChange: () -> Unit) : Feature {
    /** Everything about one destination. An answer that comes after it has changed belongs to an old trip. */
    private inner class Trip(val destination: Destination, val travel: Travel) {
        var follower: RouteFollower? = null
        var fix: Fix? = null
        var heading = 0.0
        var failed = false
        var asking = false
        var askAgainAt = Long.MIN_VALUE
        val voice = VoiceGuide(travel)

        fun moved(fix: Fix, now: Long) {
            // in a tunnel or a building the phone guesses; a guess must not lead to another route
            if (fix.accuracy > VAGUE && follower != null) return
            this.fix = fix
            follower?.moved(fix)
            heading = follower?.takeIf { !it.isOff }?.heading ?: fix.heading ?: heading
            if (follower?.hasArrived == true) return
            if ((follower == null || follower?.isOff == true) && !asking && now >= askAgainAt) {
                asking = true
                askAgainAt = now + ROUTE_EVERY_MS
                source.route(fix.place, destination.place, travel) { answered(it) }
            }
            surroundings(fix.place, now)
        }

        fun speak() {
            voice.next(progress, follower?.next)?.let(say)
        }

        private fun answered(route: Route?) {
            if (trip != this) return
            asking = false
            failed = route == null
            if (route != null) follower = RouteFollower(route).also { new -> fix?.let(new::moved) }
            follower?.let { heading = it.heading }
            speak()
            onChange()
        }
    }

    private var trip: Trip? = null
    private var streets = emptyList<Street>()
    private var streetsArea: Area? = null
    private var streetsAsking = false
    private var streetsAskAgainAt = Long.MIN_VALUE

    /** Whether positions are of any use now. */
    val needsPositions get() = trip.let { it != null && it.follower?.hasArrived != true }

    /** Without a [destination] the trip ends. */
    fun go(destination: Destination?, travel: Travel) {
        trip = destination?.let { Trip(it, travel) }
        onChange()
    }

    fun moved(fix: Fix, now: Long) {
        val trip = trip ?: return
        trip.moved(fix, now)
        trip.speak()
        onChange()
    }

    /** New streets when the user comes near the edge of the ones that are there. */
    private fun surroundings(here: Place, now: Long) {
        val travel = trip?.travel ?: return
        val reach = MapSketch.reach(travel)
        val covered = streetsArea?.let { distance(it.centre, here) + reach <= it.reach } == true
        if (covered || streetsAsking || now < streetsAskAgainAt) return
        streetsAsking = true
        streetsAskAgainAt = now + STREETS_EVERY_MS
        // twice the view: a new request only every few hundred metres
        val area = Area(here, STREETS_REACH * reach)
        source.streets(area, travel) { found ->
            streetsAsking = false
            if (found != null) {
                streets = found
                streetsArea = area
                onChange()
            }
        }
    }

    override fun run(action: Action): AckResult? {
        if (action != EndTripAction) return null
        if (trip == null) return AckResult.NO_TARGET
        go(null, Travel.FOOT)
        return AckResult.DONE
    }

    val destination get() = trip?.destination

    val progress: Progress
        get() {
            val trip = trip ?: return Progress.IDLE
            val follower = trip.follower ?: return if (trip.failed) Progress.FAILED else Progress.SEARCHING
            return if (follower.hasArrived) Progress.ARRIVED else if (follower.isOff) Progress.OFF_ROUTE else Progress.UNDERWAY
        }

    override fun state(shown: Message.Sync): List<Message>? {
        if (shown.topic != Topic.MAP) return null
        val trip = trip ?: return listOf(Message.Directions(Progress.IDLE))
        val name = trip.destination.name
        val (follower, fix) = trip.follower to trip.fix
        if (follower == null || fix == null || follower.hasArrived) return listOf(Message.Directions(progress, street = name))
        val (step, metres) = follower.next
        val directions = Message.Directions(
            progress,
            step.turn, metres.toInt(), follower.remaining.toLong(), follower.minutes,
            if (step.turn == Turn.ARRIVE) name else step.label,
        )
        val scale = trip.travel.scale
        val ahead = follower.ahead(2 * MapSketch.reach(trip.travel))
        return listOf(directions) + MapSketch.draw(fix.place, trip.heading, scale, ahead, streets)
    }

    private companion object {
        /** The servers are shared by everybody: rarely, even if the user wanders about. */
        const val ROUTE_EVERY_MS = 20_000L
        const val STREETS_EVERY_MS = 30_000L

        /** Metres. A position this inexact says nothing about the side of the street. */
        const val VAGUE = 60.0
        const val STREETS_REACH = 2.0
    }
}
