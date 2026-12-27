package dev.cmflab.companion

import android.content.Context
import android.media.MediaMetadata
import android.media.session.MediaController
import android.media.session.MediaSession
import android.media.session.MediaSessionManager
import android.media.session.PlaybackState
import android.os.Handler
import android.util.Log
import dev.cmflab.core.MediaPlayer
import dev.cmflab.core.Message
import dev.cmflab.core.MusicAction
import dev.cmflab.core.Playback

/**
 * The media sessions of the phone. Every player that shows controls on the lock screen has one, so nothing here is about
 * a particular app. [onChange] and all methods run on the thread of [handler].
 */
class MediaSessions(private val context: Context, private val handler: Handler, private val onChange: () -> Unit) {
    private val manager = context.getSystemService(MediaSessionManager::class.java)
    private var followed = emptyMap<MediaSession.Token, Followed>()
    private val listener = MediaSessionManager.OnActiveSessionsChangedListener { follow(it.orEmpty()) }

    val players: List<MediaPlayer> get() = followed.values.toList()

    /** Needs access to notifications. */
    fun start() {
        val access = NotificationAccess.component(context)
        try {
            manager.addOnActiveSessionsChangedListener(listener, access, handler)
            follow(manager.getActiveSessions(access))
        } catch (refused: SecurityException) {
            Log.i(TAG, "access was revoked in the meantime", refused)
        }
    }

    fun stop() {
        manager.removeOnActiveSessionsChangedListener(listener)
        follow(emptyList())
    }

    private fun follow(controllers: List<MediaController>) {
        val before = followed
        // keeps Android's order, and the callbacks of the sessions that are still there
        followed = controllers.associate { it.sessionToken to (before[it.sessionToken] ?: Followed(it)) }
        (before - followed.keys).values.forEach(Followed::stop)
        onChange()
    }

    private inner class Followed(private val controller: MediaController) : MediaController.Callback(), MediaPlayer {
        init {
            controller.registerCallback(this, handler)
        }

        fun stop() = controller.unregisterCallback(this)

        override fun onPlaybackStateChanged(state: PlaybackState?) = onChange()

        override fun onMetadataChanged(metadata: MediaMetadata?) = onChange()

        override val state: Message.Player
            get() {
                val metadata = controller.metadata
                fun text(vararg keys: String) = keys.firstNotNullOfOrNull { metadata?.getString(it)?.takeIf(String::isNotBlank) }.orEmpty()
                return Message.Player(
                    playback(controller.playbackState?.state),
                    text(MediaMetadata.METADATA_KEY_TITLE, MediaMetadata.METADATA_KEY_DISPLAY_TITLE),
                    text(MediaMetadata.METADATA_KEY_ARTIST, MediaMetadata.METADATA_KEY_ALBUM_ARTIST, MediaMetadata.METADATA_KEY_DISPLAY_SUBTITLE),
                )
            }

        override fun supports(action: MusicAction): Boolean {
            val wanted = when (action) {
                MusicAction.PLAY -> PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PLAY_PAUSE
                MusicAction.PAUSE -> PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_PLAY_PAUSE
                MusicAction.NEXT -> PlaybackState.ACTION_SKIP_TO_NEXT
                MusicAction.PREVIOUS -> PlaybackState.ACTION_SKIP_TO_PREVIOUS
            }
            return (controller.playbackState?.actions ?: 0) and wanted != 0L
        }

        override fun run(action: MusicAction) = with(controller.transportControls) {
            when (action) {
                MusicAction.PLAY -> play()
                MusicAction.PAUSE -> pause()
                MusicAction.NEXT -> skipToNext()
                MusicAction.PREVIOUS -> skipToPrevious()
            }
        }
    }

    private companion object {
        const val TAG = "MediaSessions"

        fun playback(state: Int?) = when (state) {
            // also while it loads or skips: the user wants to hear it, so the watch offers "pause"
            PlaybackState.STATE_PLAYING, PlaybackState.STATE_BUFFERING, PlaybackState.STATE_CONNECTING,
            PlaybackState.STATE_FAST_FORWARDING, PlaybackState.STATE_REWINDING, PlaybackState.STATE_SKIPPING_TO_NEXT,
            PlaybackState.STATE_SKIPPING_TO_PREVIOUS, PlaybackState.STATE_SKIPPING_TO_QUEUE_ITEM -> Playback.PLAYING
            PlaybackState.STATE_PAUSED, PlaybackState.STATE_STOPPED -> Playback.PAUSED
            else -> Playback.NONE
        }
    }
}
