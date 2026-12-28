package dev.cmflab.companion

import android.content.Context
import android.util.AtomicFile
import android.util.Log
import dev.cmflab.core.ChatArchive
import dev.cmflab.core.SavedChat
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.security.GeneralSecurityException

/** The recent chats on disk, encrypted with the key of [Store]. There is no file while the user does not want messages. */
class ChatFile(context: Context, private val store: Store) {
    private val file = AtomicFile(File(context.noBackupFilesDir, "chats"))

    fun read(): List<SavedChat> = synchronized(LOCK) {
        try {
            ChatArchive.decode(store.decrypt(file.readFully()))
        } catch (_: FileNotFoundException) {
            emptyList()
        } catch (unreadable: IOException) {
            startAgain(unreadable)
        } catch (unreadable: GeneralSecurityException) {
            startAgain(unreadable) // the Keystore was reset
        }
    }

    fun write(chats: List<SavedChat>): Unit = synchronized(LOCK) {
        if (!store.showMessages) return // turned off in the meantime: the file must not come back
        try {
            val bytes = store.encrypt(ChatArchive.encode(chats))
            val stream = file.startWrite()
            try {
                stream.write(bytes)
                file.finishWrite(stream)
            } catch (failed: IOException) {
                file.failWrite(stream)
                throw failed
            }
        } catch (failed: IOException) {
            Log.w(TAG, "the chats were not saved", failed)
        } catch (failed: GeneralSecurityException) {
            Log.w(TAG, "the chats were not saved", failed)
        }
    }

    fun delete() = synchronized(LOCK) { file.delete() }

    private fun startAgain(reason: Exception): List<SavedChat> {
        Log.w(TAG, "the saved chats cannot be read", reason)
        return emptyList()
    }

    private companion object {
        const val TAG = "ChatFile"

        /** The screen deletes on the main thread while the service may write on its own. */
        val LOCK = Any()
    }
}
