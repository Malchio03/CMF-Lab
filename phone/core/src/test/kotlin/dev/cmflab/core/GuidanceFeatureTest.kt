package dev.cmflab.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Test
import java.time.LocalTime

class GuidanceFeatureTest {
    private fun read(title: String?, text: String? = null, subText: String? = null) = GoogleMaps.read(title, text, subText, 0, 0)

    @Test
    fun `the form of 26_50`() {
        val noon = LocalTime.of(12, 35)
        assertEquals(
            Guidance(Turn.LEFT, 90, "First Street", noon, 1000, onto = true, instruction = "Turn left onto First Street"),
            GoogleMaps.read("90\u00A0m · Turn left onto First Street", null, "Arrive 12:35\u202FPM", 200, 1200),
        )
        assertEquals(Guidance(Turn.STRAIGHT, null, "First Street", noon, 0, instruction = "Head toward First Street"), read("Head toward First Street", null, "Arrive 12:35"))
        assertEquals(Guidance(Turn.UNKNOWN, 160, "Test Theatre", null, 0), read("160\u00A0m · Test Theatre"))
    }

    @Test
    fun `the form of 26_14`() {
        assertEquals(
            Guidance(Turn.UNKNOWN, 80, "First Street", LocalTime.of(0, 11), 0),
            read("80\u00A0m", "First Street", "14 min · 1.0\u00A0km · 12:11 AM ETA"),
        )
        assertEquals("Head north", read("", "Head north")?.words)
    }

    @Test
    fun `turns are read from the beginning of the instruction only`() {
        for ((words, turn, street) in listOf(
            Triple("Slight right onto First Street", Turn.SLIGHT_RIGHT, "First Street"),
            Triple("Turn right to stay on First Street", Turn.RIGHT, "First Street"),
            Triple("Turn right toward Turn Left Square", Turn.RIGHT, "Turn Left Square"),
            Triple("Sharp left", Turn.SHARP_LEFT, "Sharp left"),
            Triple("Make a U-turn", Turn.U_TURN, "Make a U-turn"),
            Triple("At the roundabout, take the 2nd exit onto First Street", Turn.ROUNDABOUT, "At the roundabout, take the 2nd exit onto First Street"),
            Triple("Svolta a sinistra su Via Prova", Turn.LEFT, "Via Prova"),
            Triple("Continua su Via Prova", Turn.STRAIGHT, "Via Prova"),
            Triple("Use the left lane to turn right onto First Street", Turn.UNKNOWN, "Use the left lane to turn right onto First Street"),
            Triple("Headquarters", Turn.UNKNOWN, "Headquarters"),
            Triple("Via Turn left", Turn.UNKNOWN, "Via Turn left"),
        )) assertEquals(turn to street, read(words)?.let { it.turn to it.words }, words)
    }

    @Test
    fun `distances in every unit`() {
        for ((text, metres) in listOf("1.2 km" to 1200, "1,2 km" to 1200, "12 km" to 12000, "500 ft" to 152, "1,000 ft" to 305, "0.3 mi" to 483, "100 yd" to 91)) {
            assertEquals(metres, read("$text · Turn left")?.metres, text)
        }
    }

    @Test
    fun `nothing is made up`() {
        assertNull(read(null))
        assertNull(read("90 m", ""))
        assertNull(read("Turn left", null, "Arrive soon")?.arrival)
        assertNull(read("Turn left", null, "Arrive 25:71")?.arrival)
    }

    private var now = LocalTime.of(23, 50, 40)
    private var changes = 0
    private val streets = mutableListOf<(List<Street>?) -> Unit>()
    private val asked = mutableListOf<Travel>()
    private val source = object : MapSource {
        override fun route(from: Place, to: Place, travel: Travel, done: (Route?) -> Unit) = error("nobody knows the destination")
        override fun streets(area: Area, travel: Travel, done: (List<Street>?) -> Unit) {
            asked += travel
            streets += done
        }
    }
    private val feature = GuidanceFeature(source, { now }) { changes++ }
    private fun shown() = feature.state(Message.Sync(Topic.MAP))

    @Test
    fun `the watch shows it without a map`() {
        assertNull(shown(), "the companion's own navigation has the screen")
        assertNull(feature.run(EndTripAction))
        val guidance = Guidance(Turn.LEFT, 90, "First Street", LocalTime.of(0, 5), 1000)
        feature.show(guidance)
        feature.show(guidance)
        assertEquals(1, changes, "Google Maps posts it again and again")
        val empty = Message.MapPart(0, 0, emptyList())
        assertEquals(listOf(Message.Directions(Progress.UNDERWAY, Turn.LEFT, 90, 1000, 15, "First Street"), empty), shown())
        now = LocalTime.of(0, 7)
        assertEquals(0, (shown()!!.first() as Message.Directions).minutes, "two minutes late, and not a day early")
        feature.show(guidance.copy(metres = null, arrival = null))
        assertEquals(Message.Directions(Progress.UNDERWAY, Turn.LEFT, 0, 1000, Message.MINUTES_UNKNOWN, "First Street"), shown()!!.first())
        feature.show(null)
        assertNull(shown())
        assertEquals(3, changes)
    }

    private fun lines() = shown()!!.filterIsInstance<Message.MapPart>().flatMap { it.lines }

    @Test
    fun `the streets around the user are drawn`() {
        feature.moved(Fix(start, 5.0, 0.0), 0)
        assertEquals(0, asked.size, "nobody navigates")
        val guidance = Guidance(Turn.RIGHT, 100, "Second Street", LocalTime.of(0, 5), 1000, onto = true)
        feature.show(guidance)
        feature.moved(Fix(start, 5.0, 0.0), 0)
        assertEquals(emptyList<MapLine>(), lines(), "they are not there yet")
        streets.single()(listOf(Street(1, listOf(start, at(0, 100)), "First Street"), Street(1, listOf(at(0, 100), at(90, 100)), "Second Street")))
        val (way, others) = lines().partition { it.route }
        assertEquals(listOf(MapLine.Point(0, 0), MapLine.Point(0, -47)), way.single().points, "up to the edge of the screen")
        assertEquals(1, others.size)
        feature.show(guidance.copy(words = "Third Street"))
        assertEquals(listOf(false), lines().map { it.route }, "not on the map: only the streets")
        feature.show(null)
        feature.show(guidance)
        assertEquals(emptyList<MapLine>(), lines(), "a new trip begins without the old position")
    }

    @Test
    fun `the speed tells how the user travels`() {
        for ((metres, travel) in listOf(1000L to Travel.FOOT, 4000L to Travel.BIKE, 20_000L to Travel.CAR)) {
            feature.show(null)
            feature.show(Guidance(Turn.STRAIGHT, null, "", null, 0))
            feature.moved(Fix(start, 5.0), asked.size * 60_000L)
            feature.show(Guidance(Turn.STRAIGHT, null, "", LocalTime.of(0, 5), metres))
            feature.moved(Fix(start, 5.0), asked.size * 60_000L)
            assertEquals(travel, asked.last())
            streets.last()(emptyList())
        }
        assertEquals(3, asked.size)
    }

    @Test
    fun `the button of the other app ends the trip`() {
        val guidance = Guidance(Turn.LEFT, 90, "First Street", null, 0)
        feature.show(guidance)
        assertEquals(AckResult.FAILED, feature.run(EndTripAction), "it has no button")
        feature.show(guidance) { AckResult.DONE }
        assertEquals(AckResult.DONE, feature.run(EndTripAction))
        assertNull(feature.run(MusicAction(PlayerId.SPOTIFY, Control.PLAY)))
    }
}
