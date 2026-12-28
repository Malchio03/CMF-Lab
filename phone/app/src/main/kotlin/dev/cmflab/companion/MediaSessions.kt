package dev.cmflab.companion

import android.content.Context
import android.database.ContentObserver
import android.graphics.Bitmap
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.VolumeProvider
import android.media.session.MediaController
import android.media.session.MediaSession
import android.media.session.MediaSessionManager
import android.media.session.PlaybackState
import android.os.Handler
import android.os.SystemClock
import android.provider.Settings
import android.util.Log
import androidx.core.graphics.scale
import dev.cmflab.core.Control
import dev.cmflab.core.Cover
import dev.cmflab.core.MediaPlayer
import dev.cmflab.core.Message
import dev.cmflab.core.Playback
import dev.cmflab.core.PlayerId
import dev.cmflab.core.Volume
import kotlin.math.roundToInt

/**
 * The media sessions of the players that the watch knows. Every player that shows controls on the lock screen has one, so
 * nothing here is special to an app but its name. [onChange] and all methods run on the thread of [handler].
 */
class MediaSessions(
    private val context: Context, private val store: Store, private val handler: Handler, private val onChange: () -> Unit,
) {
    private val manager = context.getSystemService(MediaSessionManager::class.java)
    private val audio = context.getSystemService(AudioManager::class.java)
    private var followed = emptyMap<MediaSession.Token, Followed>()

    /** Android tells nobody about the volume of the phone itself, but stores it in its settings. */
    private val volumes = object : ContentObserver(handler) {
        override fun onChange(selfChange: Boolean) = this@MediaSessions.onChange()
    }

    /** Each output has its own volume. */
    private val outputs = object : AudioDeviceCallback() {
        override fun onAudioDevicesAdded(added: Array<out AudioDeviceInfo>?) = onChange()
        override fun onAudioDevicesRemoved(removed: Array<out AudioDeviceInfo>?) = onChange()
    }
    private val listener = MediaSessionManager.OnActiveSessionsChangedListener { follow(it.orEmpty()) }

    val players: List<MediaPlayer> get() = followed.values.toList()

    /** Needs access to notifications. */
    fun start() {
        val access = NotificationAccess.component(context)
        context.contentResolver.registerContentObserver(Settings.System.CONTENT_URI, true, volumes)
        audio.registerAudioDeviceCallback(outputs, handler)
        try {
            manager.addOnActiveSessionsChangedListener(listener, access, handler)
            follow(manager.getActiveSessions(access))
        } catch (refused: SecurityException) {
            Log.i(TAG, "access was revoked in the meantime", refused)
        }
    }

    fun stop() {
        context.contentResolver.unregisterContentObserver(volumes)
        audio.unregisterAudioDeviceCallback(outputs)
        manager.removeOnActiveSessionsChangedListener(listener)
        follow(emptyList())
    }

    private fun follow(controllers: List<MediaController>) {
        val before = followed
        // keeps Android's order, and the callbacks of the sessions that are still there
        followed = buildMap {
            for (controller in controllers) {
                val id = PlayerId.entries.find { store.player(it) == controller.packageName } ?: continue
                put(controller.sessionToken, before[controller.sessionToken] ?: Followed(id, controller))
            }
        }
        (before - followed.keys).values.forEach(Followed::stop)
        onChange()
    }

    private inner class Followed(override val id: PlayerId, private val controller: MediaController) : MediaController.Callback(), MediaPlayer {
        init {
            controller.registerCallback(this, handler)
        }

        fun stop() = controller.unregisterCallback(this)

        override fun onPlaybackStateChanged(state: PlaybackState?) = onChange()

        /** Every question to the player for its metadata copies the picture between the apps, so it is kept. */
        private var picture = controller.metadata?.picture()
        private var made: Cover? = null

        override fun onMetadataChanged(metadata: MediaMetadata?) {
            picture = metadata?.picture()
            made = null
            onChange()
        }

        /** Made when the watch asks for the first time: most tracks play without anybody looking at their cover. */
        override val cover: Cover? get() = made ?: picture?.let(::cover)?.also { made = it }

        override fun onAudioInfoChanged(info: MediaController.PlaybackInfo) = onChange()

        override val state: Message.Player
            get() {
                val metadata = controller.metadata
                fun text(vararg keys: String) = keys.firstNotNullOfOrNull { metadata?.getString(it)?.takeIf(String::isNotBlank) }.orEmpty()
                val now = controller.playbackState
                val speed = if (now?.state == PlaybackState.STATE_PLAYING) now.playbackSpeed else 0f
                val since = if (speed == 0f) 0 else SystemClock.elapsedRealtime() - (now?.lastPositionUpdateTime ?: 0)
                return Message.Player(
                    id, playback(now?.state),
                    text(MediaMetadata.METADATA_KEY_TITLE, MediaMetadata.METADATA_KEY_DISPLAY_TITLE),
                    text(MediaMetadata.METADATA_KEY_ARTIST, MediaMetadata.METADATA_KEY_ALBUM_ARTIST, MediaMetadata.METADATA_KEY_DISPLAY_SUBTITLE),
                    volume, (speed * 10).roundToInt(),
                    // both are -1 if the player does not know them
                    position = (((now?.position ?: 0) + (since * speed).toLong()) / 1000).toInt().coerceAtLeast(0),
                    duration = ((metadata?.getLong(MediaMetadata.METADATA_KEY_DURATION) ?: 0) / 1000).toInt().coerceAtLeast(0),
                )
            }

        /** Of the loudspeaker or headphones that the player uses, unless it plays on another device. */
        private val remote get() = controller.playbackInfo.takeIf { it.playbackType == MediaController.PlaybackInfo.PLAYBACK_TYPE_REMOTE }

        private val volume: Int?
            get() {
                val remote = remote
                val fixed = if (remote == null) audio.isVolumeFixed else remote.volumeControl != VolumeProvider.VOLUME_CONTROL_ABSOLUTE
                val (step, max) = if (remote == null) audio.getStreamVolume(MUSIC) to audio.getStreamMaxVolume(MUSIC) else remote.currentVolume to remote.maxVolume
                return if (fixed || max <= 0) null else Volume(max).percent(step)
            }

        override fun setVolume(level: Int): Boolean {
            val remote = remote
            if (remote != null) {
                controller.setVolumeTo(Volume(remote.maxVolume).step(level, remote.currentVolume), 0)
                return true // what the other device makes of it comes later
            }
            val before = audio.getStreamVolume(MUSIC)
            val wanted = Volume(audio.getStreamMaxVolume(MUSIC)).step(level, before)
            audio.setStreamVolume(MUSIC, wanted, 0)
            // Android refuses without a word what could harm the user's hearing
            return wanted == before || audio.getStreamVolume(MUSIC) != before
        }

        override fun supports(control: Control): Boolean {
            val wanted = when (control) {
                Control.PLAY -> PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PLAY_PAUSE
                Control.PAUSE -> PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_PLAY_PAUSE
                Control.NEXT -> PlaybackState.ACTION_SKIP_TO_NEXT
                Control.PREVIOUS -> PlaybackState.ACTION_SKIP_TO_PREVIOUS
            }
            return (controller.playbackState?.actions ?: 0) and wanted != 0L
        }

        override fun run(control: Control) = with(controller.transportControls) {
            when (control) {
                Control.PLAY -> play()
                Control.PAUSE -> pause()
                Control.NEXT -> skipToNext()
                Control.PREVIOUS -> skipToPrevious()
            }
        }
    }

    private companion object {
        const val TAG = "MediaSessions"
        const val MUSIC = AudioManager.STREAM_MUSIC

        /** The players' own order of what is best. Some only give an address, which would have to be loaded: those have none here. */
        fun MediaMetadata.picture(): Bitmap? =
            listOf(MediaMetadata.METADATA_KEY_ALBUM_ART, MediaMetadata.METADATA_KEY_ART, MediaMetadata.METADATA_KEY_DISPLAY_ICON)
                .firstNotNullOfOrNull(::getBitmap)

        /** The middle of the picture, as a square. Null if there is not enough memory for it. */
        fun cover(picture: Bitmap): Cover? {
            // one that lives in the graphics memory cannot be read
            var image = (if (picture.config == Bitmap.Config.HARDWARE) picture.copy(Bitmap.Config.ARGB_8888, false) else picture) ?: return null
            val side = minOf(image.width, image.height)
            image = Bitmap.createBitmap(image, (image.width - side) / 2, (image.height - side) / 2, side, side)
            // by halves: in one large step the filter would skip most of the pixels
            while (image.width >= 2 * Cover.SIDE) image = image.scale(image.width / 2, image.width / 2)
            image = image.scale(Cover.SIDE, Cover.SIDE)
            return Cover.of(IntArray(Cover.SIDE * Cover.SIDE).also { image.getPixels(it, 0, Cover.SIDE, 0, 0, Cover.SIDE, Cover.SIDE) })
        }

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
