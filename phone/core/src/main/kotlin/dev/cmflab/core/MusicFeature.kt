package dev.cmflab.core

/** A media player on the phone. The Android side builds these from media sessions. */
interface MediaPlayer {
    val id: PlayerId
    val state: Message.Player

    /** Whether the player offers this now: an advertisement, for example, cannot be skipped. */
    fun supports(control: Control): Boolean

    /** Hands the action to the player. What it did shows up in its [state]. */
    fun run(control: Control)

    /** From 0 to 100. Only for a player whose state has a volume. */
    fun setVolume(level: Int)
}

/** The music screens. [players] are the present ones, the most recently used first, as Android orders them. */
class MusicFeature(private val players: () -> List<MediaPlayer>) : Feature {
    override fun state(shown: Message.Sync): List<Message>? =
        shown.player?.let { listOf(player(it)?.state ?: Message.Player(it, Playback.NONE)) }

    override fun run(action: Action): AckResult? = when (action) {
        is MusicAction -> run(action.player) { it.supports(action.control).also { can -> if (can) it.run(action.control) } }
        is VolumeAction -> run(action.player) { (it.state.volume != null).also { can -> if (can) it.setVolume(action.level) } }
        else -> null
    }

    private fun run(id: PlayerId, action: (MediaPlayer) -> Boolean): AckResult {
        val player = player(id) ?: return AckResult.NO_TARGET
        return if (action(player)) AckResult.DONE else AckResult.UNSUPPORTED
    }

    /** An app can have several sessions: the one that can be heard, or else the one that the user paused last. */
    private fun player(id: PlayerId): MediaPlayer? {
        val present = players().filter { it.id == id }
        return present.firstOrNull { it.state.playback == Playback.PLAYING }
            ?: present.firstOrNull { it.state.playback == Playback.PAUSED }
    }
}
