package dev.cmflab.core

/** A media player on the phone. The Android side builds these from media sessions. */
interface MediaPlayer {
    val id: PlayerId
    val state: Message.Player

    /** The picture of the track, if it has one. */
    val cover: Cover?

    /** Whether the player offers this now: an advertisement, for example, cannot be skipped. */
    fun supports(control: Control): Boolean

    /** Hands the action to the player. What it did shows up in its [state]. */
    fun run(control: Control)

    /** From 0 to 100. Only for a player whose state has a volume. Whether the phone let it happen. */
    fun setVolume(level: Int): Boolean
}

/** The music screens, and the covers. [players] are the present ones, the most recently used first, as Android orders them. */
class MusicFeature(private val players: () -> List<MediaPlayer>) : Feature {
    override fun state(shown: Message.Sync): List<Message>? =
        shown.player?.let { id ->
            val player = player(id)
            listOf(player?.state ?: Message.Player(id, Playback.NONE)) + when (shown.topic) {
                Topic.COVER -> player?.cover?.parts(shown.page) ?: listOf(Message.NoCover)
                else -> emptyList()
            }
        }

    override fun run(action: Action): AckResult? = when (action) {
        is MusicAction -> on(action.player) {
            if (it.supports(action.control)) {
                it.run(action.control)
                AckResult.DONE
            } else {
                AckResult.UNSUPPORTED
            }
        }
        is VolumeAction -> on(action.player) {
            when {
                it.state.volume == null -> AckResult.UNSUPPORTED
                it.setVolume(action.level) -> AckResult.DONE
                else -> AckResult.FAILED
            }
        }
        else -> null
    }

    private fun on(id: PlayerId, action: (MediaPlayer) -> AckResult) = player(id)?.let(action) ?: AckResult.NO_TARGET

    /** An app can have several sessions: the one that can be heard, or else the one that the user paused last. */
    private fun player(id: PlayerId): MediaPlayer? {
        val present = players().filter { it.id == id }
        return present.firstOrNull { it.state.playback == Playback.PLAYING }
            ?: present.firstOrNull { it.state.playback == Playback.PAUSED }
    }
}
