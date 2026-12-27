package dev.cmflab.core

import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec

/** HKDF-SHA256 (RFC 5869), for outputs of one block, which is all the protocol needs. */
internal object Hkdf {
    const val SIZE = 32

    fun hmac(key: ByteArray, vararg parts: ByteArray): ByteArray {
        val mac = Mac.getInstance("HmacSHA256")
        mac.init(SecretKeySpec(key, "HmacSHA256"))
        parts.forEach(mac::update)
        return mac.doFinal()
    }

    fun extract(salt: ByteArray, secret: ByteArray) = hmac(salt, secret)

    fun expand(key: ByteArray, purpose: String) = hmac(key, purpose.encodeToByteArray(), byteArrayOf(1))
}
