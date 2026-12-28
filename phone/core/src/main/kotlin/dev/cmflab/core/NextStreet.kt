package dev.cmflab.core

import java.text.Normalizer
import java.util.PriorityQueue
import kotlin.math.abs

/**
 * Finds on the map what another app says in words: "in 90 m turn left onto First Street". That app does not tell its
 * route, so this is only drawn if the street, the distance and the direction of the turn all agree with the map. Otherwise
 * there is no line, because a wrong one is worse than none.
 */
object NextStreet {
    private class Edge(val to: Place, val length: Double, val isNext: Boolean)

    private class Way(val at: Place, val length: Double, val before: Way?) {
        val points: List<Place> get() = generateSequence(this, Way::before).map(Way::at).toList().asReversed()
    }

    /** The way from [here] to the turn and into the next street, or nothing. [heading] is null if it is not known. */
    fun find(here: Place, heading: Double?, guidance: Guidance, streets: List<Street>): List<Place> {
        val isNext = streets.associateWith { isSame(guidance.words, it.name) }
        if (isNext.values.none { it }) return emptyList()
        val edges = mutableMapOf<Place, MutableList<Edge>>()
        for ((street, next) in isNext) for ((a, b) in street.points.zipWithNext()) {
            val length = distance(a, b)
            edges.getOrPut(a, ::mutableListOf) += Edge(b, length, next)
            edges.getOrPut(b, ::mutableListOf) += Edge(a, length, next)
        }
        val ideal = ANGLES[guidance.turn]
        return when {
            // "head toward": the direction to walk in, and not yet a turn
            guidance.turn == Turn.STRAIGHT && !guidance.onto ->
                ways(here, heading, streets, edges, FAR).firstOrNull { way -> way.before != null && edges.getValue(way.at).any(Edge::isNext) }?.points
            // without the direction of the user, left and right mean nothing
            ideal == null || !guidance.onto || heading == null -> null
            else -> turn(ways(here, heading, streets, edges, (guidance.metres ?: NEAR) + tolerance(guidance.metres)), edges, guidance, ideal)
        }.orEmpty()
    }

    private fun turn(ways: Sequence<Way>, edges: Map<Place, List<Edge>>, guidance: Guidance, ideal: Double): List<Place>? {
        val metres = guidance.metres
        var best: Pair<Way, Edge>? = null
        var bestError = Double.MAX_VALUE
        for (way in ways) {
            val before = way.before ?: continue
            val error = if (metres == null) way.length else abs(way.length - metres)
            if (error >= bestError || (metres != null && error > tolerance(metres))) continue
            val from = edges.getValue(way.at)
            // "continue onto" is where the name changes
            if (guidance.turn == Turn.STRAIGHT && from.any { it.isNext && it.to == before.at }) continue
            val edge = from.filter { it.isNext && it.to != before.at }.minByOrNull { abs(angle(before.at, way.at, it.to) - ideal) } ?: continue
            if (abs(angle(before.at, way.at, edge.to) - ideal) > LENIENT) continue
            best = way to edge
            bestError = error
        }
        val (way, first) = best ?: return null
        return way.points + along(way.at, first, edges)
    }

    /** On along the next street, as straight as it goes, but not far: nobody said where to leave it. */
    private fun along(start: Place, first: Edge, edges: Map<Place, List<Edge>>): List<Place> {
        val points = mutableListOf(start)
        var edge: Edge? = first
        var rest = BEYOND
        while (edge != null) {
            val (from, at) = points.last() to edge.to
            if (edge.length >= rest) {
                points += between(from, at, rest / edge.length)
                break
            }
            points += at
            rest -= edge.length
            edge = edges.getValue(at).filter { it.isNext && it.to !in points }.minByOrNull { abs(angle(from, at, it.to)) }
        }
        return points.drop(1)
    }

    /** Dijkstra: the shortest ways to every point that is at most [most] metres away, the nearest first. */
    private fun ways(here: Place, heading: Double?, streets: List<Street>, edges: Map<Place, List<Edge>>, most: Double) = sequence {
        val open = PriorityQueue(compareBy(Way::length))
        open += starts(here, heading, streets)
        val done = mutableSetOf<Place>()
        while (true) {
            val way = open.poll() ?: break
            if (way.length > most) break
            if (!done.add(way.at)) continue
            yield(way)
            for (edge in edges.getValue(way.at)) if (edge.to !in done) open += Way(edge.to, way.length + edge.length, way)
        }
    }

    /** From the nearest street to its next points, but never back: the turn could be behind the user already. */
    private fun starts(here: Place, heading: Double?, streets: List<Street>): List<Way> {
        val plane = Plane(here)
        val origin = Metres(0.0, 0.0)
        val (a, b, on) = streets.asSequence().flatMap { it.points.zipWithNext() }.map { (a, b) ->
            Triple(a, b, between(a, b, nearest(origin, plane.of(a), plane.of(b))))
        }.minByOrNull { plane.of(it.third).length } ?: return emptyList()
        if (plane.of(on).length > BESIDE) return emptyList()
        return listOf(a, b).filter { it != on && (heading == null || abs(turned(heading, direction(on, it))) < 90) }
            .map { Way(it, distance(on, it), Way(on, 0.0, null)) }
    }

    private fun between(a: Place, b: Place, part: Double) =
        Place(a.latitude + (b.latitude - a.latitude) * part, a.longitude + (b.longitude - a.longitude) * part)

    private fun direction(from: Place, to: Place) = Plane(from).of(to).heading

    /** Degrees from one direction to another: positive to the right, at most 180. */
    private fun turned(from: Double, to: Double) = (to - from + 540) % 360 - 180

    private fun angle(before: Place, at: Place, after: Place) = turned(direction(before, at), direction(at, after))

    private fun tolerance(metres: Int?) = maxOf(30.0, (metres ?: 0) * 0.25)

    /** Google Maps shortens names, as in "V. dei Mercanti" or "P.za Cordusio"; the map has them in full. */
    internal fun isSame(short: String, full: String): Boolean {
        val (a, b) = words(short) to words(full)
        return a.isNotEmpty() && a.size == b.size && a.zip(b).all { (one, other) -> fits(one, other) || fits(other, one) }
    }

    private fun words(name: String) = Normalizer.normalize(name.lowercase(), Normalizer.Form.NFD)
        .replace(Regex("\\p{M}"), "").replace('’', '\'').split(' ').filter(String::isNotEmpty)

    private fun fits(short: String, full: String): Boolean {
        if ('.' !in short) return short == full
        val (start, end) = short.substringBefore('.') to short.substringAfterLast('.')
        return start.isNotEmpty() && full.length >= start.length + end.length && full.startsWith(start) && full.endsWith(end)
    }

    /** What the words mean in degrees. The others do not say where the way goes on. */
    private val ANGLES = mapOf(
        Turn.STRAIGHT to 0.0, Turn.SLIGHT_LEFT to -40.0, Turn.LEFT to -90.0, Turn.SHARP_LEFT to -140.0,
        Turn.SLIGHT_RIGHT to 40.0, Turn.RIGHT to 90.0, Turn.SHARP_RIGHT to 140.0,
    )
    private const val LENIENT = 45.0

    /** Metres. Google Maps leaves the distance out when the turn is near. */
    private const val NEAR = 60

    /** More than the screen shows on foot. */
    private const val FAR = 400.0

    /** Enough to see the direction of the turn. */
    private const val BEYOND = 80.0

    /** A user this far from every street is not on one. */
    private const val BESIDE = 35.0
}
