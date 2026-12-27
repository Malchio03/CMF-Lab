package dev.cmflab.core

/** Sizes and marks of protocol/README.md. */
internal object Wire {
    const val MAX_FRAME = 128
    const val HEADER = 8
    const val TAG = 16
    const val MAX_PLAIN = MAX_FRAME - HEADER - TAG

    const val HELLO = 0x01
    const val SEALED = 0x02
    const val WELCOME = 0x81

    fun start(kind: Int) = byteArrayOf('C'.code.toByte(), 'L'.code.toByte(), 2, kind.toByte())

    fun isKind(bytes: ByteArray, kind: Int) = bytes.size >= 4 && bytes.copyOf(4).contentEquals(start(kind))
}

/** An unsigned 32-bit number, little-endian. */
internal fun ByteArray.u32(at: Int): Long = (0..3).sumOf { (this[at + it].toLong() and 0xFF) shl (8 * it) }

internal fun u32(value: Long) = ByteArray(4) { (value shr (8 * it)).toByte() }
