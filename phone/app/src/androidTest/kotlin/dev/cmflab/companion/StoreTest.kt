package dev.cmflab.companion

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import dev.cmflab.core.ChatMessage
import dev.cmflab.core.HelloId
import dev.cmflab.core.PairingCode
import dev.cmflab.core.PairingKey
import dev.cmflab.core.SavedChat
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test
import org.junit.runner.RunWith

/** Needs a device or an emulator: the Android Keystore does not exist elsewhere. */
@RunWith(AndroidJUnit4::class)
class StoreTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val key = PairingKey.of(PairingCode.random())

    @Test
    fun secretsComeBackAndAreNotReadableInTheFile() {
        Store(context).apply { pair(key); transportKey = ByteArray(16) { it.toByte() } }
        assertArrayEquals(key.toBytes(), checkNotNull(Store(context).pairing).key.toBytes())
        assertArrayEquals(ByteArray(16) { it.toByte() }, Store(context).transportKey)
        val file = context.dataDir.resolve("shared_prefs/companion.xml").readText()
        val plain = android.util.Base64.encodeToString(key.toBytes(), android.util.Base64.NO_WRAP)
        assertFalse(plain in file)
    }

    @Test
    fun chatsComeBackAreNotReadableInTheFileAndGoAwayWithTheSwitch() {
        val store = Store(context).apply { showMessages = true }
        val chats = listOf(SavedChat("key", "Ada", 5, List(2000) { ChatMessage(it.toLong(), "segreto $it") }))
        val file = context.noBackupFilesDir.resolve("chats")
        ChatFile(context, store).write(chats)
        assertEquals(chats, ChatFile(context, Store(context)).read())
        assertFalse("segreto" in file.readBytes().toString(Charsets.ISO_8859_1))
        file.writeBytes(file.readBytes().also { it[20]++ })
        assertEquals(emptyList<SavedChat>(), ChatFile(context, store).read())
        store.showMessages = false
        WatchService.messagesChanged(context)
        assertFalse(file.exists())
        ChatFile(context, store).write(chats)
        assertFalse(file.exists())
    }

    @Test
    fun aStoppingServiceCannotSpoilANewPairing() {
        val store = Store(context)
        store.pair(key)
        val old = store.generation
        store.remember(old, HelloId(9, 9))
        assertEquals(HelloId(9, 9), checkNotNull(store.pairing).lastHello)
        store.pair(PairingKey.of(PairingCode.random()))
        store.remember(old, HelloId(9, 10))
        assertEquals(HelloId.NONE, checkNotNull(store.pairing).lastHello)
    }
}
