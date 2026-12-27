package dev.cmflab.core

import kotlin.math.roundToInt

/** The steps of a phone's volume, from 0 to [max], as the percentages that the watch shows. */
class Volume(private val max: Int) {
    fun percent(step: Int): Int = (100.0 * step / max).roundToInt()

    /** The step for a level. With few steps the nearest one can be the present one: then the user still gets the next. */
    fun step(level: Int, present: Int): Int {
        val nearest = (level * max / 100.0).roundToInt()
        return if (nearest == present) present + level.compareTo(percent(present)) else nearest
    }
}
