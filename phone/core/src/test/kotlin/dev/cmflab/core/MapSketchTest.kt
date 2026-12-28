package dev.cmflab.core

import dev.cmflab.core.MapLine.Point
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import kotlin.random.Random

class MapSketchTest {
    private fun lines(parts: List<Message.MapPart>) = parts.flatMap { it.lines }

    @Test
    fun `where the user goes is up`() {
        val north = listOf(start, at(0, 60))
        assertEquals(listOf(MapLine(true, listOf(Point(0, 0), Point(0, -40)))), lines(MapSketch.draw(start, 0.0, 1.5, north, emptyList())))
        // walking east, the way north is to the left
        assertEquals(listOf(MapLine(true, listOf(Point(0, 0), Point(-40, 0)))), lines(MapSketch.draw(start, 90.0, 1.5, north, emptyList())))
    }

    @Test
    fun `lines end at the edge and come back where they return`() {
        val line = listOf(Metres(0.0, 0.0), Metres(500.0, 0.0), Metres(500.0, 10.0), Metres(0.0, 10.0))
        assertEquals(
            listOf(listOf(Metres(0.0, 0.0), Metres(116.0, 0.0)), listOf(Metres(116.0, 10.0), Metres(0.0, 10.0))),
            MapSketch.clip(line),
        )
        assertEquals(emptyList<Any>(), MapSketch.clip(listOf(Metres(200.0, -50.0), Metres(200.0, 50.0))))
        assertEquals(listOf(listOf(Metres(-116.0, 1.0), Metres(116.0, 1.0))), MapSketch.clip(listOf(Metres(-900.0, 1.0), Metres(900.0, 1.0))))
    }

    @Test
    fun `points that nobody would see are left out`() {
        val almostStraight = List(50) { Metres(it.toDouble(), if (it % 2 == 0) 0.4 else -0.4) }
        assertEquals(2, MapSketch.simplify(almostStraight).size)
        val corner = listOf(Metres(0.0, 0.0), Metres(10.0, 0.0), Metres(20.0, 0.0), Metres(20.0, 10.0))
        assertEquals(listOf(corner[0], corner[2], corner[3]), MapSketch.simplify(corner))
    }

    @Test
    fun `a line longer than a part goes on in the next one`() {
        val line = MapLine(true, List(80) { Point(it, 0) })
        val parts = MapSketch.pack(listOf(line))
        assertEquals(2, parts.size)
        assertEquals(parts[0].lines.single().points.last(), parts[1].lines.single().points.first())
        assertEquals(line.points, lines(parts).flatMap { it.points }.distinct())
    }

    @Test
    fun `however many streets there are, the map fits and the route is complete`() {
        val random = Random(1)
        fun somewhere() = at(random.nextInt(-400, 400), random.nextInt(-400, 400))
        // short enough to be seen as a whole, whatever the direction
        val route = listOf(start, at(0, 12), at(12, 12))
        repeat(200) {
            val streets = List(random.nextInt(300)) { Street(random.nextInt(3), List(random.nextInt(2, 30)) { somewhere() }) }
            val parts = MapSketch.draw(start, random.nextDouble(360.0), 1.5, route, streets)
            assertTrue(parts.size <= Message.MAP_PARTS_MAX)
            // encoding checks the sizes; decoding gives the same back, so nothing was cut or wrapped around
            assertEquals(parts, parts.map { Message.decode(it.encode()) })
            assertEquals(3, lines(parts).filter { it.route }.flatMap { it.points }.distinct().size)
        }
    }
}
