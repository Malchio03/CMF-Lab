package dev.cmflab.companion

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Shader
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.cmflab.core.PlayerId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CopyOnWriteArrayList

/**
 * On the watch: pair, open Spotify, look at the cover, "next", then the middle button, which is "pause" only if it knows that music plays,
 * then two clicks of the crown.
 */
@RunWith(AndroidJUnit4::class)
class MusicTest : WatchTest() {
    private val asked = CopyOnWriteArrayList<String>()
    private val audio by lazy { context.getSystemService(AudioManager::class.java) }
    private val volumeBefore by lazy { audio.getStreamVolume(AudioManager.STREAM_MUSIC) }
    private lateinit var session: MediaSession

    override fun clean() {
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
            .putString(MediaMetadata.METADATA_KEY_ARTIST, "Test Artist")
            .putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, picture()).build(),
    )

    /** Wider than high, so that the sides have to go: they are green. */
    private fun picture() = Bitmap.createBitmap(800, 640, Bitmap.Config.ARGB_8888).also {
        val canvas = Canvas(it)
        canvas.drawColor(Color.GREEN)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        paint.shader = LinearGradient(80f, 0f, 720f, 640f, Color.rgb(230, 60, 90), Color.rgb(30, 40, 120), Shader.TileMode.CLAMP)
        canvas.drawRect(80f, 0f, 720f, 640f, paint)
        paint.shader = null
        paint.color = Color.WHITE
        paint.textSize = 220f
        canvas.drawText("CMF", 160f, 390f, paint)
    }

    private fun MediaSession.playing(state: Int) = setPlaybackState(
        PlaybackState.Builder().setState(state, 0, 1f)
            .setActions(PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_SKIP_TO_NEXT).build(),
    )
}
