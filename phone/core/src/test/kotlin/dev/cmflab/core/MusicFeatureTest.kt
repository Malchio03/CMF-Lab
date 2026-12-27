package dev.cmflab.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class MusicFeatureTest {
    private class FakePlayer(playback: Playback, title: String, val supported: Set<MusicAction> = MusicAction.entries.toSet()) : MediaPlayer {
        override var state = Message.Player(playback, title, "Artist")
        val ran = mutableListOf<MusicAction>()
        override fun supports(action: MusicAction) = action in supported
        override fun run(action: MusicAction) {
            ran += action
        }
    }

    private val players = mutableListOf<FakePlayer>()
    private val feature = MusicFeature { players }

    private fun title() = (feature.state(Message.Sync(Topic.MUSIC))?.single() as Message.Player).title

    @Test
    fun `the player that is heard comes before the ones that are paused`() {
        players += FakePlayer(Playback.NONE, "idle")
        players += FakePlayer(Playback.PAUSED, "podcast")
        players += FakePlayer(Playback.PAUSED, "older")
        assertEquals("podcast", title())
        players += FakePlayer(Playback.PLAYING, "music")
        assertEquals("music", title())
        assertEquals(AckResult.DONE, feature.run(MusicAction.NEXT))
        assertEquals(listOf(emptyList(), emptyList(), emptyList(), listOf(MusicAction.NEXT)), players.map { it.ran })
    }

    @Test
    fun `without a player there is nothing to play and no target`() {
        assertEquals(listOf(Message.Player(Playback.NONE, "", "")), feature.state(Message.Sync(Topic.MUSIC)))
        assertEquals(AckResult.NO_TARGET, feature.run(MusicAction.PLAY))
        players += FakePlayer(Playback.NONE, "idle")
        assertEquals(AckResult.NO_TARGET, feature.run(MusicAction.PLAY))
    }

    @Test
    fun `an action that the player does not offer is not tried`() {
        players += FakePlayer(Playback.PLAYING, "advertisement", setOf(MusicAction.PAUSE))
        assertEquals(AckResult.UNSUPPORTED, feature.run(MusicAction.NEXT))
        assertEquals(emptyList<MusicAction>(), players.single().ran)
    }
}
