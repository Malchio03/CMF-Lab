package dev.cmflab.core

/** Where the user is, as the GPS sees it. [heading] in degrees, null while standing still. */
data class Fix(val place: Place, val accuracy: Double, val heading: Double? = null)

/** Finds the user on a [route], one [Fix] after the other. */
class RouteFollower(val route: Route) {
    private val plane = Plane(route.points.first())
    private val points = route.points.map(plane::of)

    /** Metres from the start to each point. */
    private val reached = points.zipWithNext { a, b -> (b - a).length }.runningFold(0.0, Double::plus)
    private val total get() = reached.last()

    /** Metres along the route. */
    private var along = 0.0
    private var strays = 0

    /** After several positions beside the route. One alone is often only a bad position. */
    val isOff get() = strays >= STRAYS

    var hasArrived = false
        private set

    fun moved(fix: Fix) {
        val here = plane.of(fix.place)
        val tolerance = NEAR + fix.accuracy.coerceAtMost(NEAR)
        // The next stretch first: where a route crosses itself, or comes back on the same street, the user is where they
        // were a moment ago and not at the other end. The rest is for somebody who found the route again elsewhere.
        val found = search(here, along - BACK..along + AHEAD, tolerance) ?: search(here, 0.0..total, tolerance)
        if (found == null) {
            strays++
            return
        }
        strays = 0
        along = found
        hasArrived = hasArrived || total - along < ARRIVED
    }

    /** The next step and the metres to it. */
    val next: Pair<Step, Double>
        get() {
            val step = route.steps.firstOrNull { reached[it.at] > along + DONE } ?: route.steps.last()
            return step to (reached[step.at] - along).coerceAtLeast(0.0)
        }

    val remaining get() = total - along

    val minutes get() = Math.ceil(route.seconds * remaining / total.coerceAtLeast(1.0) / 60).toInt()

    /** The compass direction of the route here. */
    val heading: Double
        get() = (at((along + LOOK).coerceAtMost(total)) - at((along + LOOK).coerceAtMost(total) - LOOK)).heading

    /** What is left of the route, from the user on, as far as [metres]. */
    fun ahead(metres: Double): List<Place> {
        val first = reached.indexOfFirst { it > along }
        if (first < 0) return emptyList()
        val rest = (first..points.lastIndex).takeWhile { it == first || reached[it - 1] < along + metres }.map(route.points::get)
        return listOf(place(along)) + rest
    }

    private fun search(here: Metres, stretch: ClosedRange<Double>, tolerance: Double): Double? = (0 until points.lastIndex)
        .filter { reached[it] <= stretch.endInclusive && reached[it + 1] >= stretch.start }
        .map { index ->
            val fraction = nearest(here, points[index], points[index + 1])
            val point = points[index] + (points[index + 1] - points[index]) * fraction
            reached[index] + fraction * (reached[index + 1] - reached[index]) to (here - point).length
        }
        .filter { it.second <= tolerance }
        .minByOrNull { it.second }?.first

    private fun segment(metres: Double): Pair<Int, Double> {
        val index = reached.indexOfLast { it <= metres }.coerceIn(0, points.lastIndex - 1)
        val length = reached[index + 1] - reached[index]
        return index to if (length == 0.0) 0.0 else ((metres - reached[index]) / length).coerceIn(0.0, 1.0)
    }

    private fun at(metres: Double): Metres {
        val (index, fraction) = segment(metres)
        return points[index] + (points[index + 1] - points[index]) * fraction
    }

    private fun place(metres: Double): Place {
        val (index, fraction) = segment(metres)
        val (a, b) = route.points[index] to route.points[index + 1]
        return Place(a.latitude + (b.latitude - a.latitude) * fraction, a.longitude + (b.longitude - a.longitude) * fraction)
    }

    private companion object {
        /** How far beside the route still counts as on it, before the accuracy of the position. */
        const val NEAR = 25.0
        const val STRAYS = 3
        const val ARRIVED = 15.0

        /** A turn this close is behind the user, as far as the GPS can tell. */
        const val DONE = 3.0
        const val BACK = 30.0
        const val AHEAD = 150.0

        /** Long enough for a steady direction in spite of short pieces. */
        const val LOOK = 12.0
    }
}
