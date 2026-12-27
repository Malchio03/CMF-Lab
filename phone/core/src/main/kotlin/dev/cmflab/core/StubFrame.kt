package dev.cmflab.core

import java.nio.ByteBuffer
import java.security.GeneralSecurityException
import java.util.zip.CRC32
import javax.crypto.Cipher
import javax.crypto.spec.IvParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * The SDK firmware's own envelope around app messages: docs/abi-1.4.md, "Writing a host", in cmf-watch-sdk. Its key can
 * be read by anyone nearby, so it protects nothing. Our own encryption is inside: see [WatchSession].
 */
internal class StubFrame(val opcode: Int, val plain: ByteArray)

internal class StubEnvelope(key: ByteArray) {
    private val key = SecretKeySpec(key, "AES")

    fun seal(opcode: Int, plain: ByteArray): ByteArray {
        val body = cipher(Cipher.ENCRYPT_MODE).doFinal(plain + u32(crc(plain)))
        return ByteBuffer.allocate(HEADER + body.size)
            .put(HEAD).putShort(body.size.toShort()).putShort(SYSTEM).putShort(1).putShort(1).putShort(opcode.toShort())
            .put(body).array()
    }

    /** Null for a frame under another key: those belong to the manufacturer's app, which shares the link. */
    fun open(frame: ByteArray): StubFrame? {
        val header = ByteBuffer.wrap(frame)
        if (header.getShort(3) != SYSTEM) return null
        val body = try {
            cipher(Cipher.DECRYPT_MODE).doFinal(frame, HEADER, frame.size - HEADER)
        } catch (_: GeneralSecurityException) {
            return null
        }
        if (body.size < 4) return null
        val plain = body.copyOf(body.size - 4)
        return if (body.u32(plain.size) == crc(plain)) StubFrame(header.getShort(9).toInt() and 0xFFFF, plain) else null
    }

    private fun cipher(mode: Int) = Cipher.getInstance("AES/CBC/PKCS5Padding").apply { init(mode, key, IV) }

    private fun crc(bytes: ByteArray) = CRC32().apply { update(bytes) }.value

    companion object {
        const val HEADER = 11
        const val HEAD = 0xF5.toByte()
        private const val SYSTEM = 0xFFFF.toShort()
        private val IV = IvParameterSpec("5051525354555657606162636465665a".hexToByteArray())
    }
}

/** Puts frames together again: Bluetooth cuts them into notifications. */
internal class StubReassembler {
    private var buffer = ByteArray(0)

    fun feed(bytes: ByteArray): List<ByteArray> {
        buffer += bytes
        val frames = mutableListOf<ByteArray>()
        while (true) {
            val start = buffer.indexOf(StubEnvelope.HEAD)
            if (start < 0) {
                buffer = ByteArray(0)
                break
            }
            buffer = buffer.copyOfRange(start, buffer.size)
            if (buffer.size < StubEnvelope.HEADER) break
            val length = StubEnvelope.HEADER + (ByteBuffer.wrap(buffer).getShort(1).toInt() and 0xFFFF)
            if (length > MAX_FRAME) {
                buffer = buffer.copyOfRange(1, buffer.size) // that was no start of a frame: look for the next
                continue
            }
            if (buffer.size < length) break
            frames += buffer.copyOf(length)
            buffer = buffer.copyOfRange(length, buffer.size)
        }
        return frames
    }

    fun clear() {
        buffer = ByteArray(0)
    }

    private companion object {
        /** Well above what the firmware sends, so that a wrong length cannot make us wait for ever. */
        const val MAX_FRAME = 4096
    }
}
