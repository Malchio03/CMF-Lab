package dev.cmflab.companion

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Handler
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import android.util.Log
import dev.cmflab.core.Announcement
import java.text.DecimalFormat
import java.text.DecimalFormatSymbols
import java.util.Locale

/**
 * Says the directions with the phone's own voice, wherever the phone plays navigation: its speaker or the headphones.
 * Music gets quieter for that long. Everything here runs on [handler].
 */
class Voice(private val context: Context, private val store: Store, private val handler: Handler) {
    private val audio = checkNotNull(context.getSystemService(AudioManager::class.java))
    private val attributes = AudioAttributes.Builder()
        .setUsage(AudioAttributes.USAGE_ASSISTANCE_NAVIGATION_GUIDANCE).setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build()
    private val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK).setAudioAttributes(attributes).build()
    private var engine: TextToSpeech? = null
    private var isReady = false

    /** What came while the engine was starting: only the newest is still true. */
    private var waiting: String? = null
    private var number = 0

    fun say(announcement: Announcement) {
        if (!store.speak) return
        val text = words(context, announcement)
        if (engine == null) start()
        if (isReady) speak(text) else waiting = text
    }

    /** Stops in the middle of a word, and lets the engine go. */
    fun stop() {
        engine?.shutdown()
        engine = null
        isReady = false
        waiting = null
        audio.abandonAudioFocusRequest(focus)
    }

    private fun start() {
        var created: TextToSpeech? = null
        created = TextToSpeech(context) { result -> handler.post { if (engine === created) started(result) } }
        engine = created
    }

    private fun started(result: Int) {
        val engine = engine ?: return
        // the language of the words, which is not always that of the phone
        val language = Locale.forLanguageTag(context.getString(R.string.voice_language))
        if (result != TextToSpeech.SUCCESS || engine.setLanguage(language) < TextToSpeech.LANG_AVAILABLE) {
            Log.w(TAG, "the phone has no voice for $language") // stays silent for this trip; the watch still shows the way
            return
        }
        engine.setAudioAttributes(attributes)
        engine.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
            override fun onStart(id: String) = Unit
            override fun onDone(id: String) {
                finished++
                ended(id)
            }

            override fun onStop(id: String, interrupted: Boolean) = ended(id)
            override fun onError(id: String, code: Int) {
                Log.w(TAG, "an announcement failed: $code")
                ended(id)
            }

            @Deprecated("Android wants it, but calls the one with the code")
            override fun onError(id: String) = ended(id)
        })
        isReady = true
        waiting?.let(::speak)
        waiting = null
    }

    private fun speak(text: String) {
        // refused during a call, for example: then it is better to be silent
        if (audio.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) return
        number++
        engine?.speak(text, TextToSpeech.QUEUE_FLUSH, null, number.toString())
    }

    /** The music comes back, unless something newer is being said. */
    private fun ended(id: String) {
        handler.post {
            if (id == number.toString()) audio.abandonAudioFocusRequest(focus)
        }
    }

    companion object {
        private const val TAG = "Voice"

        /** How many announcements were said to the end, for the tests: nobody listens there. */
        @Volatile
        internal var finished = 0
            private set

        internal fun words(context: Context, announcement: Announcement): String = when (announcement) {
            Announcement.OffRoute -> context.getString(R.string.voice_off_route)
            Announcement.NoRoute -> context.getString(R.string.voice_no_route)
            Announcement.Arrived -> context.getString(R.string.voice_arrived)
            is Announcement.Next -> {
                val turn = if (announcement.exit > 0) context.getString(R.string.voice_exit, announcement.exit)
                else context.resources.getStringArray(R.array.voice_turns)[announcement.turn.ordinal]
                val action = if (announcement.street.isEmpty()) turn else context.getString(R.string.voice_onto, turn, announcement.street)
                val metres = announcement.metres
                when {
                    metres == null -> context.getString(R.string.voice_now, action)
                    metres <= 1000 -> context.getString(R.string.voice_in_metres, metres.toString(), action)
                    else -> {
                        val symbols = DecimalFormatSymbols(Locale.forLanguageTag(context.getString(R.string.voice_language)))
                        context.getString(R.string.voice_in_kilometres, DecimalFormat("0.#", symbols).format(metres / 1000.0), action)
                    }
                }
            }
        }
    }
}
