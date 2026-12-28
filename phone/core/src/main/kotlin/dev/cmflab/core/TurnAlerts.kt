package dev.cmflab.core

import java.time.LocalTime

/**
 * Decides which directions of another navigation app deserve a notification of their own, for a watch that can only show
 * notifications. The other app changes its own every few seconds, and a watch that shakes each time is of no use: a turn
 * is told when it becomes the next one, and again shortly before it.
 */
class TurnAlerts(private val now: () -> LocalTime = LocalTime::now) {
    private enum class Stage { NOTHING, FIRST, SOON }

    private var instruction: String? = null
    private var stage = Stage.NOTHING
    private var nearest = Int.MAX_VALUE
    private var travel: Travel? = null

    /** To be called with everything the other app says, and with null when it stops. Whether the user is to be told now. */
    fun next(guidance: Guidance?): Boolean {
        if (guidance == null) {
            instruction = null
            travel = null
            return false
        }
        travel = travel ?: guidance.travel(now())
        val metres = guidance.metres
        // Straight on needs no words. What is not understood and has no distance is no turn, but "Rerouting", for example.
        if (guidance.turn == Turn.STRAIGHT || (guidance.turn == Turn.UNKNOWN && metres == null)) return false
        val soon = (travel ?: Travel.BIKE).soon
        // two turns in a row can have the same words: then the distance jumps up, by more than a position can be wrong
        if (guidance.instruction != instruction || (metres != null && metres - nearest.toDouble() > soon)) {
            instruction = guidance.instruction
            stage = Stage.NOTHING
            nearest = Int.MAX_VALUE
        }
        if (metres != null) nearest = minOf(nearest, metres)
        val reached = when {
            metres == null -> Stage.FIRST
            metres <= soon -> Stage.SOON
            metres <= soon * JUST_BEFORE -> Stage.NOTHING // it is told in a moment anyway
            else -> Stage.FIRST
        }
        if (reached <= stage) return false
        stage = reached
        return true
    }

    private companion object {
        const val JUST_BEFORE = 1.5
    }
}
