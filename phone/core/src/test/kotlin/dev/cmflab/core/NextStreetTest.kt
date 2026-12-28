package dev.cmflab.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import kotlin.math.roundToInt

class NextStreetTest {
    /** First Street goes north. Cross Street crosses it after 100 m, Side Street leaves it to the east after 200 m. */
    private val town = listOf(
        Street(1, listOf(at(0, -200), at(0, 100), at(0, 200), at(0, 300)), "First Street"),
        Street(1, listOf(at(-300, 100), at(0, 100), at(300, 100)), "Cross Street"),
        Street(1, listOf(at(0, 200), at(50, 200), at(90, 230)), "Side Street"),
        Street(1, listOf(at(0, 300), at(0, 500)), "Upper Street"),
    )

    private fun find(turn: Turn, metres: Int?, street: String, onto: Boolean = true, heading: Double? = 0.0, north: Int = 0) =
        NextStreet.find(at(0, north), heading, Guidance(turn, metres, street, null, 0, onto), town)

    @Test
    fun `the way leads to the turn and into the street`() {
        fun metres(way: List<Place>) = way.map { Plane(start).of(it) }.map { it.x.roundToInt() to it.y.roundToInt() }
        assertEquals(listOf(0 to 0, 0 to 100, -80 to 100), metres(find(Turn.LEFT, 100, "Cross Street")), "it ends soon after the turn")
        assertEquals(listOf(0 to 0, 0 to 100, 80 to 100), metres(find(Turn.RIGHT, 90, "Cross Street")))
        assertEquals(listOf(0 to 0, 0 to 100, 0 to 200, 50 to 200, 74 to 218), metres(find(Turn.RIGHT, 200, "Side Street")))
        assertEquals(listOf(0 to 250, 0 to 300, 0 to 380), metres(find(Turn.STRAIGHT, null, "Upper Street", north = 250)))
    }

    @Test
    fun `nothing is drawn if the map says something else`() {
        val none = emptyList<Place>()
        assertEquals(none, find(Turn.LEFT, 200, "Side Street"), "it is on the right")
        assertEquals(none, find(Turn.RIGHT, 350, "Side Street"), "it is not that far")
        assertEquals(none, find(Turn.RIGHT, null, "Side Street"), "without a distance the turn is near")
        assertEquals(none, find(Turn.LEFT, 100, "Other Street"))
        assertEquals(none, find(Turn.LEFT, 100, "Cross Street", heading = null), "left of what?")
        assertEquals(none, find(Turn.RIGHT, 100, "Cross Street", onto = false), "the turn itself is somewhere else")
        assertEquals(none, find(Turn.ROUNDABOUT, 100, "Cross Street"))
        assertEquals(none, find(Turn.LEFT, 50, "Cross Street", north = 150), "the turn is behind the user")
        assertEquals(none, NextStreet.find(at(150, 0), 0.0, Guidance(Turn.LEFT, 100, "Cross Street", null, 0, true), town), "not on a street")
    }

    @Test
    fun `heading toward a street ends there`() {
        assertEquals(listOf(at(0, 0), at(0, 100)), find(Turn.STRAIGHT, null, "Cross Street", onto = false, heading = null))
    }

    @Test
    fun `short names are recognised`() {
        for ((short, full) in listOf(
            "V. dei Mercanti" to "Via dei Mercanti", "P.za Prova" to "Piazza Prova", "S.da Vecchia" to "Strada Vecchia",
            "Via S. Prospero" to "Via San Prospero", "Via Nicolo" to "Via Nicolò", "C.so Prova" to "Corso Prova",
        )) assertTrue(NextStreet.isSame(short, full), short)
        for ((short, full) in listOf("V. Prova" to "Corso Prova", "Via Prova" to "Via Prova Nuova", "" to "", "Via Uno" to "Via Due")) {
            assertFalse(NextStreet.isSame(short, full), short)
        }
    }
}
