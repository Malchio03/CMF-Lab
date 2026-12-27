package dev.cmflab.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class VolumeTest {
    @Test
    fun `small changes on the watch reach every step of the phone`() {
        for (max in listOf(7, 10, 15, 25, 100, 150)) {
            val volume = Volume(max)
            for (start in listOf(0, max)) {
                val (way, end) = if (start == 0) 5 to max else -5 to 0
                var step = start
                var turns = 0
                while (step != end) {
                    val next = volume.step((volume.percent(step) + way).coerceIn(0, 100), step)
                    assert(next in 0..max && (next - step) * way > 0) { "stuck at $step of $max" }
                    step = next
                    turns++
                }
                // one turn for each step, or for each 5 % if the steps are finer
                assert(turns <= maxOf(max.coerceAtMost(25), 21)) { "$turns turns for $max steps" }
            }
        }
    }

    @Test
    fun `the present level changes nothing`() {
        val volume = Volume(15)
        for (step in 0..15) assertEquals(step, volume.step(volume.percent(step), step))
    }
}
