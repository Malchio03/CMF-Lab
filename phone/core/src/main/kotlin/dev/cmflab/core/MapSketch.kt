package dev.cmflab.core

import dev.cmflab.core.MapLine.Point
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * Draws the surroundings of the user for the watch: turned to where they go, cut to the screen, with as few points as
 * the eye accepts, and never more than three messages.
 */
object MapSketch {
    // What the watch shows of the map, in units of two pixels: see draw() in watch/app/src/map.rs
    private const val SIDE = 116.0
    private const val TOP = -101.0
    private const val BOTTOM = 40.0

    /** Metres from the user to the farthest corner, in units. */
    private const val REACH = 155

    /** A detail smaller than this many units is left out. */
    private const val DETAIL = 1.0

    fun reach(travel: Travel) = REACH * travel.scale

    fun draw(here: Place, heading: Double, scale: Double, route: List<Place>, streets: List<Street>): List<Message.MapPart> {
        val plane = Plane(here)
        fun lines(places: List<Place>): List<List<Metres>> {
            val onScreen = places.map { plane.of(it).rotated(heading) * (1 / scale) }.map { Metres(it.x, -it.y) }
            return clip(onScreen).map(::simplify).filter { line -> line.zipWithNext { a, b -> (b - a).length }.sum() >= 3 * DETAIL }
        }
        val near = streets.flatMap { street -> lines(street.points).map { street.rank to it } }
            .sortedBy { (rank, line) -> rank * RANK_WEIGHT + line.minOf(Metres::length) }
        return pack(lines(route).map { MapLine(true, it.rounded()) } + near.map { MapLine(false, it.second.rounded()) })
    }

    /** One rank less is worth being this many units farther away. */
    private const val RANK_WEIGHT = 40

    private fun List<Metres>.rounded() = map { Point(it.x.roundToInt(), it.y.roundToInt()) }

    /** The parts of a line that are on the screen. */
    internal fun clip(line: List<Metres>): List<List<Metres>> {
        val parts = mutableListOf<MutableList<Metres>>()
        for ((a, b) in line.zipWithNext()) {
            // Liang-Barsky: each edge of the screen allows a range of the segment, from 0 at a to 1 at b
            var enter = 0.0
            var leave = 1.0
            val (dx, dy) = b - a
            for ((step, room) in listOf(-dx to a.x + SIDE, dx to SIDE - a.x, -dy to a.y - TOP, dy to BOTTOM - a.y)) {
                when {
                    step == 0.0 -> if (room < 0) leave = -1.0
                    step < 0 -> enter = maxOf(enter, room / step)
                    else -> leave = minOf(leave, room / step)
                }
            }
            if (enter >= leave) continue
            val start = a + (b - a) * enter
            if (enter > 0 || parts.isEmpty() || parts.last().last() != a) parts += mutableListOf(start)
            parts.last() += if (leave == 1.0) b else a + (b - a) * leave
        }
        return parts
    }

    /** Douglas-Peucker: keeps the point that is farthest from the straight line, as long as one is visibly off it. */
    internal fun simplify(line: List<Metres>): List<Metres> {
        if (line.size < 3) return line
        val (first, last) = line.first() to line.last()
        val offsets = line.map { point -> (point - (first + (last - first) * nearest(point, first, last))).length }
        val farthest = offsets.indices.maxBy(offsets::get)
        if (offsets[farthest] <= DETAIL) return listOf(first, last)
        return simplify(line.take(farthest + 1)).dropLast(1) + simplify(line.drop(farthest))
    }

    /** Fills the parts in the order of the lines. What does not fit any more is left out. */
    internal fun pack(lines: List<MapLine>): List<Message.MapPart> {
        val parts = mutableListOf<MutableList<MapLine>>()
        var room = 0
        for (line in lines) {
            var rest = line.points
            while (rest.size >= 2) {
                if (room < MIN_LINE) {
                    if (parts.size == Message.MAP_PARTS_MAX) return numbered(parts)
                    parts += mutableListOf<MapLine>()
                    room = Message.LINES_MAX
                }
                val points = rest.take(minOf((room - 1) / 2, Message.LINE_POINTS_MAX))
                parts.last() += MapLine(line.route, points)
                room -= 1 + 2 * points.size
                rest = rest.drop(points.size - 1) // the next piece begins where this one ends
            }
        }
        return numbered(parts)
    }

    private const val MIN_LINE = 1 + 2 * 2

    private fun numbered(parts: List<List<MapLine>>) =
        parts.mapIndexed { index, lines -> Message.MapPart(index, parts.size, lines) }.ifEmpty { listOf(Message.MapPart(0, 0, emptyList())) }

    init {
        check(listOf(SIDE, TOP, BOTTOM).all { abs(it) <= 127 }) { "a coordinate has to fit in a signed byte" }
    }
}
