package dev.cmflab.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class VoiceGuideTest {
    private val right = Step(Turn.RIGHT, "Second Street", 2)
    private val arrive = Step(Turn.ARRIVE, "", 3)

    /** What is said while the user comes closer to a step, one metre after the other. */
    private fun VoiceGuide.approach(step: Step, from: Int, to: Int = 0) =
        (from downTo to).mapNotNull { next(Progress.UNDERWAY, step to it.toDouble()) }

    @Test
    fun `a turn is told three times`() {
        val said = VoiceGuide(Travel.FOOT).approach(right, 287)
        assertEquals(listOf(300, 40, null), said.map { (it as Announcement.Next).metres })
        assertEquals(Announcement.Next(Turn.RIGHT, 300, "Second Street"), said.first())
        assertEquals(listOf(2300, 400, null), VoiceGuide(Travel.CAR).approach(right, 2310).map { (it as Announcement.Next).metres })
    }

    @Test
    fun `a turn that is near already is told less often`() {
        assertEquals(listOf(50, null), VoiceGuide(Travel.FOOT).approach(right, 52).map { (it as Announcement.Next).metres })
        assertEquals(listOf<Int?>(null), VoiceGuide(Travel.FOOT).approach(right, 9).map { (it as Announcement.Next).metres })
    }

    @Test
    fun `two turns that look alike are two turns`() {
        val guide = VoiceGuide(Travel.FOOT)
        guide.approach(right, 100)
        assertEquals(3, guide.approach(right.copy(), 100).size)
    }

    @Test
    fun `straight on is silent, and the arrival is said once`() {
        val guide = VoiceGuide(Travel.FOOT)
        assertEquals(emptyList<Announcement>(), guide.approach(Step(Turn.STRAIGHT, "Long Street", 1), 300))
        assertEquals(listOf(200, 40), guide.approach(arrive, 200).map { (it as Announcement.Next).metres })
        assertEquals(Announcement.Arrived, guide.next(Progress.ARRIVED, null))
        assertEquals(null, guide.next(Progress.ARRIVED, null))
    }

    @Test
    fun `trouble is said once, and back on the way the turn is told again`() {
        val guide = VoiceGuide(Travel.FOOT)
        assertEquals(Announcement.NoRoute, guide.next(Progress.FAILED, null))
        assertEquals(1, guide.approach(right, 200, 100).size)
        assertEquals(Announcement.OffRoute, guide.next(Progress.OFF_ROUTE, right to 100.0))
        assertEquals(null, guide.next(Progress.OFF_ROUTE, right to 100.0))
        assertEquals(Announcement.Next(Turn.RIGHT, 100, "Second Street"), guide.next(Progress.UNDERWAY, right to 100.0))
    }
}
