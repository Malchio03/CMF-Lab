package dev.cmflab.core

import dev.cmflab.core.PlayerId.METROLIST
import dev.cmflab.core.PlayerId.SPOTIFY
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class MusicFeatureTest {
    private class FakePlayer(
        override val id: PlayerId, playback: Playback, title: String, val supported: Set<Control> = Control.entries.toSet(), volume: Int? = 40,
    ) : MediaPlayer {
        override var state = Message.Player(id, playback, title, "Artist", volume)
        override var cover: Cover? = null
        val ran = mutableListOf<Any>()
        override fun supports(control: Control) = control in supported
        override fun run(control: Control) {
            ran += control
        }

        var isLoudEnough = false
        override fun setVolume(level: Int) = !isLoudEnough.also { ran += level }
    }

    private val players = mutableListOf<FakePlayer>()
    private val feature = MusicFeature { players }

    private fun title(id: PlayerId) = (feature.state(Message.Sync(Topic.MUSIC, player = id))?.single() as Message.Player).title

    @Test
    fun `of the sessions of an app, the one that is heard comes before the ones that are paused`() {
        players += FakePlayer(SPOTIFY, Playback.NONE, "idle")
        players += FakePlayer(SPOTIFY, Playback.PAUSED, "podcast")
        players += FakePlayer(SPOTIFY, Playback.PAUSED, "older")
        assertEquals("podcast", title(SPOTIFY))
        players += FakePlayer(SPOTIFY, Playback.PLAYING, "music")
        assertEquals("music", title(SPOTIFY))
        assertEquals(AckResult.DONE, feature.run(MusicAction(SPOTIFY, Control.NEXT)))
        assertEquals(listOf(emptyList(), emptyList(), emptyList(), listOf<Any>(Control.NEXT)), players.map { it.ran })
    }

    @Test
    fun `a command never reaches the other app, even if only that one is heard`() {
        players += FakePlayer(SPOTIFY, Playback.PLAYING, "music")
        assertEquals("", title(METROLIST))
        assertEquals(AckResult.NO_TARGET, feature.run(MusicAction(METROLIST, Control.PAUSE)))
        assertEquals(AckResult.NO_TARGET, feature.run(VolumeAction(METROLIST, 100)))
        assertEquals(emptyList<Any>(), players.single().ran)
    }

    @Test
    fun `without a player there is nothing to play and no target`() {
        assertEquals(listOf(Message.Player(SPOTIFY, Playback.NONE)), feature.state(Message.Sync(Topic.MUSIC, player = SPOTIFY)))
        assertEquals(AckResult.NO_TARGET, feature.run(MusicAction(SPOTIFY, Control.PLAY)))
        players += FakePlayer(SPOTIFY, Playback.NONE, "idle")
        assertEquals(AckResult.NO_TARGET, feature.run(MusicAction(SPOTIFY, Control.PLAY)))
    }

    @Test
    fun `what the player does not offer is not tried`() {
        players += FakePlayer(SPOTIFY, Playback.PLAYING, "advertisement", setOf(Control.PAUSE), volume = null)
        assertEquals(AckResult.UNSUPPORTED, feature.run(MusicAction(SPOTIFY, Control.NEXT)))
        assertEquals(AckResult.UNSUPPORTED, feature.run(VolumeAction(SPOTIFY, 50)))
        assertEquals(emptyList<Any>(), players.single().ran)
    }

    @Test
    fun `a cover comes with the player, a few parts at a time`() {
        val asked = Message.Sync(Topic.COVER, player = SPOTIFY, page = 72)
        assertEquals(listOf(Message.Player(SPOTIFY, Playback.NONE), Message.NoCover), feature.state(asked))
        players += FakePlayer(SPOTIFY, Playback.PLAYING, "music")
        assertEquals(listOf(players.single().state, Message.NoCover), feature.state(asked))
        val cover = Cover.of(IntArray(Cover.SIDE * Cover.SIDE) { it })
        players.single().cover = cover
        assertEquals(listOf(players.single().state) + cover.parts(72), feature.state(asked))
    }

    @Test
    fun `the volume goes to the player as a level`() {
        players += FakePlayer(METROLIST, Playback.PAUSED, "song")
        assertEquals(AckResult.DONE, feature.run(VolumeAction(METROLIST, 55)))
        assertEquals(listOf<Any>(55), players.single().ran)
        players.single().isLoudEnough = true
        assertEquals(AckResult.FAILED, feature.run(VolumeAction(METROLIST, 60)), "the phone protects the user's hearing")
    }
}
