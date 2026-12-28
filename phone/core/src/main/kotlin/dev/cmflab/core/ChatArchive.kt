package dev.cmflab.core

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.IOException

/** Chats as bytes. Whoever stores them has to encrypt them. */
object ChatArchive {
    private const val VERSION = 1

    fun encode(chats: List<SavedChat>): ByteArray {
        val bytes = ByteArrayOutputStream()
        DataOutputStream(bytes).run {
            writeByte(VERSION)
            writeInt(chats.size)
            for (chat in chats) {
                text(chat.key)
                text(chat.name)
                writeLong(chat.time)
                writeInt(chat.messages.size)
                for (message in chat.messages) {
                    writeLong(message.time)
                    text(message.text)
                }
            }
        }
        return bytes.toByteArray()
    }

    /** Throws [IOException] for anything else, such as the file of a newer version. */
    fun decode(bytes: ByteArray): List<SavedChat> = DataInputStream(ByteArrayInputStream(bytes)).run {
        if (readByte().toInt() != VERSION) throw IOException("unknown version")
        val chats = List(count()) { SavedChat(text(), text(), readLong(), List(count()) { ChatMessage(readLong(), text()) }) }
        if (available() > 0) throw IOException("something follows")
        chats
    }

    // not writeUTF: it takes 64 KB at most
    private fun DataOutputStream.text(text: String) {
        val bytes = text.encodeToByteArray()
        writeInt(bytes.size)
        write(bytes)
    }

    private fun DataInputStream.text(): String = ByteArray(count()).also(::readFully).decodeToString()

    /** Everything that is counted takes a byte at least, so a larger number is wrong and must not reserve memory. */
    private fun DataInputStream.count(): Int = readInt().also { if (it !in 0..available()) throw IOException("a count of $it") }
}
