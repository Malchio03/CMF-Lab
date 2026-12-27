package dev.cmflab.core

/** A media player on the phone. The Android side builds these from media sessions. */
interface MediaPlayer {
    val state: Message.Player

    /** Whether the player offers this now: an advertisement, for example, cannot be skipped. */
    fun supports(action: MusicAction): Boolean

    /** Hands the action to the player. What it did shows up in its [state]. */
    fun run(action: MusicAction)
}

/** The music screen. [players] are the present ones, the most recently used first, as Android orders them. */
class MusicFeature(private val players: () -> List<MediaPlayer>) : Feature {
    override fun state(shown: Message.Sync): List<Message>? =
        if (shown.topic == Topic.MUSIC) listOf(player()?.state ?: Message.Player(Playback.NONE, "", "")) else null

    override fun run(action: Action): AckResult? {
        if (action !is MusicAction) return null
        val player = player() ?: return AckResult.NO_TARGET
        if (!player.supports(action)) return AckResult.UNSUPPORTED
        player.run(action)
        return AckResult.DONE
    }

    /** The one that can be heard, or else the one that the user paused last. */
    private fun player(): MediaPlayer? {
        val present = players()
        return present.firstOrNull { it.state.playback == Playback.PLAYING }
            ?: present.firstOrNull { it.state.playback == Playback.PAUSED }
    }
}
