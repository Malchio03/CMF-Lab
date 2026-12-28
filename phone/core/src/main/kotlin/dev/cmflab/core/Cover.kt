package dev.cmflab.core

import java.util.zip.CRC32

/**
 * The picture of a track, as the watch wants it: small, and in squares of 4 by 4 pixels. A square has two colours in RGB565,
 * and for each pixel two bits: the first colour, the second, or one of two between them. Graphics cards call this DXT1.
 */
class Cover private constructor(private val squares: ByteArray) {
    /** Tells the watch whether this is the picture it has. Made from the picture, so it is also right after a restart. */
    val number: Int = CRC32().apply { update(squares) }.value.toInt() and 0xFFFF

    /** The parts that answer a watch that asks for [first]. */
    fun parts(first: Int): List<Message.CoverPart> = (first until minOf(first + PARTS_AT_ONCE, PARTS)).map {
        Message.CoverPart(number, it, squares.asList().subList(it * PART_BYTES, (it + 1) * PART_BYTES))
    }

    companion object {
        /** Pixels along a side. */
        const val SIDE = 120
        const val PARTS = 75
        const val PART_BYTES = SIDE * SIDE / 2 / PARTS

        /** With the player before them, as many messages as the watch can hold. */
        const val PARTS_AT_ONCE = 3

        /** From [SIDE] rows of [SIDE] pixels, as Android gives them: 0xAARRGGBB. */
        fun of(pixels: IntArray): Cover {
            require(pixels.size == SIDE * SIDE) { "a cover of ${pixels.size} pixels" }
            val out = ByteArray(PARTS * PART_BYTES)
            for (square in 0 until out.size / 8) {
                val corner = square / (SIDE / 4) * 4 * SIDE + square % (SIDE / 4) * 4
                pack(IntArray(16) { pixels[corner + it / 4 * SIDE + it % 4] }).copyInto(out, square * 8)
            }
            return Cover(out)
        }

        private fun pack(pixels: IntArray): ByteArray {
            // the two that differ most: the others lie more or less between them
            var ends = pixels[0] to pixels[0]
            for (a in pixels) for (b in pixels) if (distance(a, b) > distance(ends.first, ends.second)) ends = a to b
            val (first, second) = to565(ends.first) to to565(ends.second)
            val colours = listOf(from565(first), from565(second)).let { (a, b) -> listOf(a, b, between(a, b), between(b, a)) }
            val choices = pixels.foldIndexed(0) { at, bits, pixel -> bits or (colours.indices.minBy { distance(colours[it], pixel) } shl 2 * at) }
            return byteArrayOf(
                first.toByte(), (first shr 8).toByte(), second.toByte(), (second shr 8).toByte(),
                choices.toByte(), (choices shr 8).toByte(), (choices shr 16).toByte(), (choices shr 24).toByte(),
            )
        }

        private fun channels(colour: Int) = intArrayOf(colour shr 16 and 0xFF, colour shr 8 and 0xFF, colour and 0xFF)

        private fun distance(a: Int, b: Int): Int {
            val red = (a shr 16 and 0xFF) - (b shr 16 and 0xFF)
            val green = (a shr 8 and 0xFF) - (b shr 8 and 0xFF)
            val blue = (a and 0xFF) - (b and 0xFF)
            return red * red + green * green + blue * blue
        }

        private fun between(more: Int, less: Int): Int {
            val (a, b) = channels(more) to channels(less)
            return a.indices.fold(0) { colour, i -> colour shl 8 or (2 * a[i] + b[i]) / 3 }
        }

        private fun to565(colour: Int): Int {
            val (red, green, blue) = channels(colour)
            return red * 31 / 255 shl 11 or (green * 63 / 255 shl 5) or blue * 31 / 255
        }

        private fun from565(colour: Int): Int =
            (colour shr 11) * 255 / 31 shl 16 or ((colour shr 5 and 63) * 255 / 63 shl 8) or (colour and 31) * 255 / 31
    }
}
