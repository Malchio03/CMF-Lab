package dev.cmflab.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class RouteFollowerTest {
    private val follower = RouteFollower(corner())

    private fun walk(east: Number, north: Number, accuracy: Double = 5.0) = follower.moved(Fix(at(east, north), accuracy))

    @Test
    fun `the next turn comes closer and then the one after it is next`() {
        walk(4, 110)
        assertEquals(Turn.RIGHT, follower.next.first.turn)
        assertEquals(190.0, follower.next.second, 1.0)
        assertEquals(390.0, follower.remaining, 1.0)
        assertEquals(8, follower.minutes) // 600 s for 500 m
        assertEquals(0.0, follower.heading, 1.0)
        walk(-3, 290)
        assertEquals(10.0, follower.next.second, 1.0)
        walk(20, 303)
        assertEquals(Turn.ARRIVE, follower.next.first.turn)
        assertEquals(180.0, follower.next.second, 1.0)
        assertEquals(90.0, follower.heading, 1.0)
        assertFalse(follower.hasArrived)
        walk(190, 300)
        assertTrue(follower.hasArrived)
    }

    @Test
    fun `one bad position is not a wrong turn, three are`() {
        walk(0, 100)
        walk(90, 100)
        walk(90, 110)
        assertFalse(follower.isOff)
        walk(0, 110)
        repeat(3) { walk(90, 120) }
        assertTrue(follower.isOff)
        assertEquals(390.0, follower.remaining, 1.0)
        walk(0, 200)
        assertFalse(follower.isOff)
    }

    @Test
    fun `a vague position is given more room`() {
        repeat(3) { walk(40, 100, accuracy = 30.0) }
        assertFalse(follower.isOff)
        repeat(3) { walk(40, 100, accuracy = 5.0) }
        assertTrue(follower.isOff)
    }

    @Test
    fun `on a way there and back the user is where they were a moment ago`() {
        val there = RouteFollower(checkNotNull(OpenStreetMap.route(routeJson(
            arrayOf("depart", "", "Dead End", listOf(start, at(0, 500))),
            arrayOf("turn", "uturn", "Dead End", listOf(at(0, 500), at(2, 0))),
            arrayOf("arrive", "", "", listOf(at(2, 0), at(2, 0))),
        ))))
        for (north in 0..500 step 20) there.moved(Fix(at(1, north), 5.0))
        assertEquals(500.0, there.remaining, 5.0)
        assertFalse(there.hasArrived, "the end is beside the start")
        for (north in 480 downTo 100 step 20) there.moved(Fix(at(1, north), 5.0))
        assertEquals(100.0, there.remaining, 5.0)
        assertEquals(180.0, there.heading, 1.0)
    }

    @Test
    fun `what lies ahead begins at the user`() {
        walk(5, 250)
        val ahead = follower.ahead(100.0)
        assertEquals(listOf(50.0, 250.0), ahead.zipWithNext(::distance).map { Math.round(it / 10) * 10.0 }.let { listOf(it[0], it[0] + it[1]) })
        assertEquals(250.0, distance(start, ahead.first()), 1.0)
    }
}
