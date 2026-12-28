package dev.cmflab.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import java.time.LocalTime

class TurnAlertsTest {
    private val alerts = TurnAlerts { LocalTime.NOON }
    private var remaining = 1000 // in 15 minutes: on foot

    private fun says(title: String) = alerts.next(GoogleMaps.read(title, null, "Arrive 12:15", 0, remaining))

    /** The distances at which the user is told, coming closer by ten metres each time. */
    private fun told(words: String, from: Int) = (from downTo 0 step 10).filter { says("$it m · $words") }

    @Test
    fun `a turn is told twice, however often Maps says it`() {
        assertEquals(listOf(250, 40), told("Turn right onto Second Street", 250))
        assertEquals(listOf(90, 40), told("Turn left onto Third Street", 90))
        assertFalse(says("0 m · Turn left onto Third Street"))
    }

    @Test
    fun `a turn that is near already is told once`() {
        assertEquals(listOf(40), told("Turn right", 60))
        assertEquals(listOf(20), told("Turn left", 20))
    }

    @Test
    fun `a car is told earlier`() {
        remaining = 20_000
        assertEquals(listOf(2000, 400), told("Turn right", 2000))
    }

    @Test
    fun `the same words again are another turn, a wrong position is not`() {
        assertEquals(listOf(200, 40), told("Turn right", 200))
        assertFalse(says("30 m · Turn right"))
        assertTrue(says("200 m · Turn right"))
    }

    @Test
    fun `straight on and what is no turn stay silent, the destination does not`() {
        assertFalse(says("Head toward First Street"))
        assertFalse(says("300 m · Continue onto First Street"))
        assertTrue(says("300 m · Turn left"))
        assertFalse(says("Rerouting"))
        assertFalse(says("290 m · Turn left"), "it was told before")
        assertEquals(listOf(160, 40), told("Test Theatre", 160))
    }

    @Test
    fun `a turn without a distance is told once, and again when it is near`() {
        assertTrue(says("Turn left"))
        assertFalse(says("Turn left"))
        assertFalse(says("100 m · Turn left"))
        assertTrue(says("40 m · Turn left"))
    }

    @Test
    fun `a new trip begins anew`() {
        assertTrue(says("300 m · Turn left"))
        assertFalse(alerts.next(null))
        assertTrue(says("300 m · Turn left"))
    }
}
