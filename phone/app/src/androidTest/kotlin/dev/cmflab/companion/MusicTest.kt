package dev.cmflab.companion

import android.media.AudioManager
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.cmflab.core.PlayerId
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CopyOnWriteArrayList

/**
 * On the watch: pair, open Spotify, "next", then the middle button, which is "pause" only if it knows that music plays,
 * then two clicks of the crown.
 */
@RunWith(AndroidJUnit4::class)
class MusicTest : WatchTest() {
    private val asked = CopyOnWriteArrayList<String>()
    private val audio by lazy { context.getSystemService(AudioManager::class.java) }
    private val volumeBefore by lazy { audio.getStreamVolume(AudioManager.STREAM_MUSIC) }
    private lateinit var session: MediaSession

    @After
    fun release() {
        session.release()
        audio.setStreamVolume(AudioManager.STREAM_MUSIC, volumeBefore, 0)
        store.setPlayer(PlayerId.SPOTIFY, "")
    }

    @Test
    fun theWatchControlsAMediaSession() {
        store.setPlayer(PlayerId.SPOTIFY, context.packageName)
        val half = audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC) / 2
        assertTrue(volumeBefore >= 0) // read before it changes
        audio.setStreamVolume(AudioManager.STREAM_MUSIC, half, 0)
        session = player()
        allowNotificationAccess()
        WatchService.startIfWanted(context)
        waitUntil("two commands") { asked.size >= 2 }
        Thread.sleep(500) // a doubled command would arrive now
        assertEquals(listOf("next", "pause"), asked.toList())
        waitUntil("more volume") { audio.getStreamVolume(AudioManager.STREAM_MUSIC) > half }
    }

    /** A player like any other, as far as the system can tell. */
    private fun player() = MediaSession(context, "test").apply {
        setCallback(object : MediaSession.Callback() {
            override fun onPlay() = did("play", PlaybackState.STATE_PLAYING)
            override fun onPause() = did("pause", PlaybackState.STATE_PAUSED)
            override fun onSkipToNext() {
                title("Second Song")
                did("next", PlaybackState.STATE_PLAYING)
            }
        }, android.os.Handler(context.mainLooper))
        title("First Song")
        playing(PlaybackState.STATE_PLAYING)
        isActive = true
    }

    private fun MediaSession.did(what: String, state: Int) {
        playing(state)
        asked += what
    }

    private fun MediaSession.title(title: String) = setMetadata(
        MediaMetadata.Builder().putString(MediaMetadata.METADATA_KEY_TITLE, title)
            .putString(MediaMetadata.METADATA_KEY_ARTIST, "Test Artist").build(),
    )

    private fun MediaSession.playing(state: Int) = setPlaybackState(
        PlaybackState.Builder().setState(state, 0, 1f)
            .setActions(PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_SKIP_TO_NEXT).build(),
    )
}
