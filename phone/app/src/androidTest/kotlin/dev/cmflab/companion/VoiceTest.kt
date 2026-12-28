package dev.cmflab.companion

import android.content.res.Configuration
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import dev.cmflab.core.Announcement
import dev.cmflab.core.Turn
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import java.util.Locale

@RunWith(AndroidJUnit4::class)
class VoiceTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext

    private fun said(language: String, announcement: Announcement): String {
        val configuration = Configuration(context.resources.configuration).apply { setLocale(Locale.forLanguageTag(language)) }
        return Voice.words(context.createConfigurationContext(configuration), announcement)
    }

    @Test
    fun theWordsAreWholeSentences() {
        assertEquals("Tra 300 metri svolta a destra in Via Roma", said("it", Announcement.Next(Turn.RIGHT, 300, "Via Roma")))
        assertEquals("Tra 2,3 chilometri mantieni la sinistra", said("it", Announcement.Next(Turn.SLIGHT_LEFT, 2300, "")))
        assertEquals("Ora alla rotatoria prendi l'uscita 2 in Via Po", said("it", Announcement.Next(Turn.ROUNDABOUT, null, "Via Po", 2)))
        assertEquals("Tra 40 metri arrivi a destinazione", said("it", Announcement.Next(Turn.ARRIVE, 40, "")))
        assertEquals("In 2 kilometres turn sharp left onto High Street", said("en", Announcement.Next(Turn.SHARP_LEFT, 2000, "High Street")))
        assertEquals("You will hear English where there is no translation", "Now turn around", said("fr", Announcement.Next(Turn.U_TURN, null, "")))
        // none is missing; VoiceGuide never tells an unknown turn
        for (turn in Turn.entries - Turn.UNKNOWN) for (language in listOf("it", "en")) said(language, Announcement.Next(turn, null, ""))
    }
}
