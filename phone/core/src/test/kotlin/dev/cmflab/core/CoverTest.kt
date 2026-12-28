package dev.cmflab.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNotEquals
import org.junit.jupiter.api.Test

class CoverTest {
    private fun cover(pixel: (x: Int, y: Int) -> Int) = Cover.of(IntArray(Cover.SIDE * Cover.SIDE) { pixel(it % Cover.SIDE, it / Cover.SIDE) })

    private fun Cover.bytes() = (0 until Cover.PARTS step Cover.PARTS_AT_ONCE).flatMap(::parts).flatMap { it.squares }.map { it.toInt() and 0xFF }

    /** As the watch draws it. */
    private fun shown(bytes: List<Int>, x: Int, y: Int): List<Int> {
        val square = bytes.drop((y / 4 * (Cover.SIDE / 4) + x / 4) * 8).take(8)
        val ends = listOf(square[0] or (square[1] shl 8), square[2] or (square[3] shl 8))
            .map { listOf((it shr 11) * 255 / 31, (it shr 5 and 63) * 255 / 63, (it and 31) * 255 / 31) }
        val (more, less) = when (square[4 + y % 4] shr x % 4 * 2 and 3) {
            0 -> ends[0] to ends[0]
            1 -> ends[1] to ends[1]
            2 -> ends[0] to ends[1]
            else -> ends[1] to ends[0]
        }
        return more.zip(less) { a, b -> (2 * a + b) / 3 }
    }

    @Test
    fun `the watch sees nearly the colours of the picture`() {
        val pixel = { x: Int, y: Int -> (x * 2 shl 16) or (y * 2 shl 8) or if (x > 60) 200 else 30 }
        val bytes = cover(pixel).bytes()
        assertEquals(7200, bytes.size)
        for (y in 0 until Cover.SIDE step 7) for (x in 0 until Cover.SIDE step 5) {
            val wanted = pixel(x, y).let { listOf(it shr 16, it shr 8 and 0xFF, it and 0xFF) }
            val error = shown(bytes, x, y).zip(wanted) { a, b -> kotlin.math.abs(a - b) }.max()
            assert(error <= 12) { "$x, $y: $error" }
        }
    }

    @Test
    fun `the parts come in groups`() {
        val cover = cover { _, _ -> 0 }
        assertEquals(listOf(0, 1, 2), cover.parts(0).map { it.part })
        assertEquals(listOf(72, 73, 74), cover.parts(72).map { it.part })
        assertEquals(emptyList<Int>(), cover.parts(255).map { it.part })
    }

    @Test
    fun `the number belongs to the picture`() {
        assertEquals(cover { x, _ -> x }.number, cover { x, _ -> x }.number)
        assertNotEquals(cover { x, _ -> x }.number, cover { _, y -> y }.number)
    }
}
