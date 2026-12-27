package dev.cmflab.core

import java.security.MessageDigest

/** Identifies a HELLO. The watch never repeats one, and later ones are higher. */
data class HelloId(val epoch: Long, val number: Long) : Comparable<HelloId> {
    override fun compareTo(other: HelloId) = compareValuesBy(this, other, HelloId::epoch, HelloId::number)

    companion object {
        /** Lower than anything a watch sends, for a new pairing. */
        val NONE = HelloId(0, 0)
    }
}

/** The phone's side of protocol/README.md, "Handshake". */
internal object Handshake {
    const val NONCE = 16
    private const val HELLO_SIZE = 12 + Wire.TAG

    /** The id of a HELLO from someone who knows the key; null for anything else. */
    fun readHello(key: PairingKey, bytes: ByteArray): HelloId? {
        if (bytes.size != HELLO_SIZE || !Wire.isKind(bytes, Wire.HELLO)) return null
        val tag = bytes.copyOfRange(12, HELLO_SIZE)
        // isEqual takes the same time wherever the first difference is
        if (!MessageDigest.isEqual(tag, tag(key, bytes.copyOf(12)))) return null
        return HelloId(bytes.u32(4), bytes.u32(8))
    }

    /** The WELCOME for a HELLO that [readHello] accepted, and the session it opens. The nonce must be random. */
    fun answer(key: PairingKey, hello: ByteArray, nonce: ByteArray): Pair<ByteArray, Channel> {
        require(nonce.size == NONCE)
        val body = Wire.start(Wire.WELCOME) + nonce
        val session = Hkdf.extract(hello.copyOfRange(4, 12) + nonce, key.toBytes())
        val channel = Channel(
            sealKey = Hkdf.expand(session, "cmflab v2 phone to watch"),
            openKey = Hkdf.expand(session, "cmflab v2 watch to phone"),
        )
        return body + tag(key, hello, body) to channel
    }

    private fun tag(key: PairingKey, vararg parts: ByteArray) =
        Hkdf.hmac(Hkdf.expand(key.toBytes(), "cmflab v2 handshake"), *parts).copyOf(Wire.TAG)
}
