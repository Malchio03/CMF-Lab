package dev.cmflab.core

import java.security.GeneralSecurityException
import javax.crypto.Cipher
import javax.crypto.spec.IvParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * One encrypted session, seen from the phone: ChaCha20-Poly1305 with a key per direction and a counter that only grows.
 * There is no way to reset the counters: the same counter twice with the same key would reveal both messages.
 */
internal class Channel(sealKey: ByteArray, openKey: ByteArray) {
    private val sealKey = SecretKeySpec(sealKey, "ChaCha20")
    private val openKey = SecretKeySpec(openKey, "ChaCha20")
    private var next = 0L
    private var expected = 0L

    /** Null once every counter was used: the session is over. */
    fun seal(plain: ByteArray): ByteArray? {
        require(plain.size <= Wire.MAX_PLAIN) { "${plain.size} bytes do not fit in a frame" }
        if (next > MAX_COUNTER) return null
        val counter = next++
        val header = Wire.start(Wire.SEALED) + u32(counter)
        return header + cipher(Cipher.ENCRYPT_MODE, sealKey, counter, header).doFinal(plain)
    }

    /** Null for a frame that is forged, repeated, late or not a sealed one. It then changes nothing. */
    fun open(frame: ByteArray): ByteArray? {
        if (frame.size !in Wire.HEADER + Wire.TAG..Wire.MAX_FRAME || !Wire.isKind(frame, Wire.SEALED)) return null
        val counter = frame.u32(4)
        if (counter < expected) return null
        val header = frame.copyOf(Wire.HEADER)
        val plain = try {
            cipher(Cipher.DECRYPT_MODE, openKey, counter, header).doFinal(frame, Wire.HEADER, frame.size - Wire.HEADER)
        } catch (_: GeneralSecurityException) {
            return null
        }
        // only after the tag was checked: a forged high counter must not lock the real frames out
        expected = counter + 1
        return plain
    }

    private fun cipher(mode: Int, key: SecretKeySpec, counter: Long, header: ByteArray): Cipher {
        val nonce = ByteArray(4) + u32(counter) + ByteArray(4)
        return Cipher.getInstance(ALGORITHM).apply {
            init(mode, key, IvParameterSpec(nonce))
            updateAAD(header)
        }
    }

    private companion object {
        const val MAX_COUNTER = 0xFFFF_FFFFL

        /** One cipher, two names: the first is the JDK's, the second the one that Android documents. */
        val ALGORITHM = listOf("ChaCha20-Poly1305", "ChaCha20/Poly1305/NoPadding").first {
            try {
                Cipher.getInstance(it)
                true
            } catch (_: GeneralSecurityException) {
                false
            }
        }
    }
}
