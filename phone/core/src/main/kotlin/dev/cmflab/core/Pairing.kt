package dev.cmflab.core

import java.security.SecureRandom

/**
 * The 24 digits the phone shows: 22 random ones and 2 check digits (ISO 7064 MOD 97-10), which let the watch notice a
 * typing mistake. See protocol/README.md, "Pairing".
 */
class PairingCode private constructor(val digits: String) {
    companion object {
        const val LENGTH = 24

        fun random(random: SecureRandom = SecureRandom()): PairingCode =
            withCheckDigits(String(CharArray(LENGTH - 2) { '0' + random.nextInt(10) }))

        /** Null unless these are 24 digits with the right check digits. */
        fun parse(digits: String): PairingCode? = digits
            .takeIf { it.length == LENGTH && it.all { c -> c in '0'..'9' } && remainder(it) == 1 }
            ?.let(::PairingCode)

        internal fun withCheckDigits(digits: String): PairingCode {
            val check = 98 - remainder(digits + "00")
            return PairingCode(digits + check.toString().padStart(2, '0'))
        }

        private fun remainder(digits: String) = digits.fold(0) { r, d -> (r * 10 + (d - '0')) % 97 }
    }
}

/** The long-term secret both sides derive from the code. [toString] does not show it, so that it stays out of logs. */
class PairingKey private constructor(private val bytes: ByteArray) {
    /** For storage only. */
    fun toBytes(): ByteArray = bytes.copyOf()

    override fun toString() = "PairingKey(hidden)"

    companion object {
        fun of(code: PairingCode) =
            PairingKey(Hkdf.extract("cmflab v2 pairing".encodeToByteArray(), code.digits.encodeToByteArray()))

        fun fromBytes(bytes: ByteArray): PairingKey {
            require(bytes.size == Hkdf.SIZE) { "a pairing key has ${Hkdf.SIZE} bytes" }
            return PairingKey(bytes.copyOf())
        }
    }
}
