package dev.cmflab.core

/** The streets around the user. Asks for new ones when the user comes near the edge of the ones that are there. */
class Surroundings(private val source: MapSource, private val onChange: () -> Unit) {
    var streets = emptyList<Street>()
        private set
    private var known: Pair<Area, Travel>? = null
    private var asking = false
    private var askAgainAt = Long.MIN_VALUE

    fun moved(here: Place, travel: Travel, now: Long) {
        val reach = MapSketch.reach(travel)
        val covered = known?.let { (area, by) -> by == travel && distance(area.centre, here) + reach <= area.reach } == true
        if (covered || asking || now < askAgainAt) return
        asking = true
        askAgainAt = now + EVERY_MS
        // twice the view: a new request only every few hundred metres
        val area = Area(here, WIDER * reach)
        source.streets(area, travel) { found ->
            asking = false
            if (found != null) {
                streets = found
                known = area to travel
                onChange()
            }
        }
    }

    private companion object {
        /** The servers are shared by everybody: rarely, even if the user wanders about. */
        const val EVERY_MS = 30_000L
        const val WIDER = 2.0
    }
}
