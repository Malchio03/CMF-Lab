package dev.cmflab.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class NavigationFeatureTest {
    private val routes = mutableListOf<(Route?) -> Unit>()
    private val streets = mutableListOf<(List<Street>?) -> Unit>()
    private val source = object : MapSource {
        override fun route(from: Place, to: Place, travel: Travel, done: (Route?) -> Unit) {
            routes += done
        }

        override fun streets(area: Area, travel: Travel, done: (List<Street>?) -> Unit) {
            streets += done
        }
    }
    private var changes = 0
    private val said = mutableListOf<Announcement>()
    private val navigation = NavigationFeature(source, said::add) { changes++ }
    private val station = Destination("Station", at(200, 300))

    private fun shown() = checkNotNull(navigation.state(Message.Sync(Topic.MAP)))
    private fun directions() = shown().first() as Message.Directions
    private fun walk(east: Number, north: Number, now: Long) = navigation.moved(Fix(at(east, north), 5.0), now)

    @Test
    fun `from the choice of a destination to the arrival`() {
        assertEquals(listOf(Message.Directions(Progress.IDLE)), shown())
        assertFalse(navigation.needsPositions)
        navigation.go(station, Travel.FOOT)
        assertTrue(navigation.needsPositions)
        assertEquals(listOf(Message.Directions(Progress.SEARCHING, street = "Station")), shown())
        walk(0, 0, 0)
        walk(0, 5, 1000)
        assertEquals(1, routes.size, "one question is enough")
        routes.single()(corner())
        assertEquals(Message.Directions(Progress.UNDERWAY, Turn.RIGHT, 295, 495, 10, "Second Street"), directions())
        assertTrue(shown().drop(1).all { it is Message.MapPart })
        walk(50, 300, 60_000)
        assertEquals("Station", directions().street)
        walk(195, 300, 90_000)
        assertEquals(listOf(Message.Directions(Progress.ARRIVED, street = "Station")), shown())
        assertFalse(navigation.needsPositions)
    }

    @Test
    fun `a whole walk is told`() {
        navigation.go(station, Travel.FOOT)
        walk(0, 0, 0)
        routes.single()(corner())
        for (north in 1..300) walk(0, north, north * 1000L)
        for (east in 1..200) walk(east, 300, 300_000L + east * 1000)
        fun turn(metres: Int?) = Announcement.Next(Turn.RIGHT, metres, "Second Street")
        fun end(metres: Int) = Announcement.Next(Turn.ARRIVE, metres, "")
        assertEquals(listOf(turn(300), turn(40), turn(null), end(200), end(40), Announcement.Arrived), said)
    }

    @Test
    fun `the watch can end the trip`() {
        assertEquals(AckResult.NO_TARGET, navigation.run(EndTripAction))
        navigation.go(station, Travel.FOOT)
        walk(0, 0, 0)
        assertEquals(AckResult.DONE, navigation.run(EndTripAction))
        routes.single()(corner())
        assertEquals(listOf(Message.Directions(Progress.IDLE)), shown(), "the late route belongs to nobody")
        assertFalse(navigation.needsPositions)
    }

    @Test
    fun `off the route it asks for another one, but not all the time`() {
        navigation.go(station, Travel.FOOT)
        walk(0, 0, 0)
        routes.last()(corner())
        for (second in 1..19L) walk(200, 0, second * 1000)
        assertEquals(Progress.OFF_ROUTE, directions().state)
        assertEquals(1, routes.size)
        walk(200, 0, 21_000)
        assertEquals(2, routes.size)
        routes.last()(null)
        assertEquals(Progress.OFF_ROUTE, directions().state, "the old route is better than none")
    }

    @Test
    fun `a guess in a tunnel is not a wrong turn`() {
        navigation.go(station, Travel.FOOT)
        walk(0, 0, 0)
        routes.last()(corner())
        for (second in 1..30L) navigation.moved(Fix(at(400, 0), 300.0), second * 1000)
        assertEquals(Progress.UNDERWAY, directions().state)
        assertEquals(1, routes.size)
    }

    @Test
    fun `without an answer it says so and tries again later`() {
        navigation.go(station, Travel.FOOT)
        walk(0, 0, 0)
        routes.last()(null)
        assertEquals(Progress.FAILED, directions().state)
        walk(0, 0, 10_000)
        assertEquals(1, routes.size)
        walk(0, 0, 20_000)
        assertEquals(2, routes.size)
    }

    @Test
    fun `an answer for the destination before is ignored`() {
        navigation.go(station, Travel.FOOT)
        walk(0, 0, 0)
        navigation.go(Destination("Museum", at(-500, 0)), Travel.FOOT)
        routes.single()(corner())
        assertEquals(Message.Directions(Progress.SEARCHING, street = "Museum"), directions())
        navigation.go(null, Travel.FOOT)
        assertEquals(Progress.IDLE, directions().state)
    }

    @Test
    fun `streets are asked for once in an area`() {
        navigation.go(station, Travel.FOOT)
        walk(0, 0, 0)
        routes.last()(corner())
        streets.single()(listOf(Street(0, listOf(at(-50, 20), at(50, 20)))))
        val street = shown().filterIsInstance<Message.MapPart>().flatMap { it.lines }.single { !it.route }
        assertEquals(listOf(-25, 25), street.points.map { it.x })
        walk(0, 100, 60_000)
        assertEquals(1, streets.size)
        walk(0, 299, 120_000)
        assertEquals(2, streets.size)
    }
}
