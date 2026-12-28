package dev.cmflab.core

/** Divides the messages of a chat into pages that fit both the protocol and the watch's screen. */
internal object TextPages {
    private const val ELLIPSIS = "…"

    /** Two parts, less the bytes that are lost if a character of four bytes does not fit at the end of the first. */
    private const val BYTES_MAX = Message.PARTS_MAX * Message.TEXT_MAX - 3

    /** The watch has room for 9 lines. Its letters differ in width; so many fit even if all are capitals. */
    private const val LINES_MAX = 9
    private const val LINE_LENGTH = 19

    /** So far back a cut looks for a gap between words. */
    private const val WORD = 15

    /** The page with the newest messages first, but each to be read from top to bottom. There is always one. */
    fun of(messages: List<String>): List<String> {
        val pages = mutableListOf<String>()
        var page = ""
        for (piece in messages.asReversed().asSequence().map(String::trim).filter(String::isNotEmpty).flatMap(::pieces)) {
            val longer = if (page.isEmpty()) piece else piece + "\n" + page
            if (fits(longer)) {
                page = longer
            } else {
                pages += page
                if (pages.size == Message.PAGES_MAX) return pages
                page = piece
            }
        }
        return pages + page
    }

    fun parts(page: String): List<String> {
        val first = page.cutToBytes(Message.TEXT_MAX)
        val rest = page.substring(first.length)
        return if (rest.isEmpty()) listOf(first) else listOf(first, rest)
    }

    /** A message, or its pieces if it is too long for a page. The end comes first, because the newest page is filled first. */
    private fun pieces(message: String): Sequence<String> = sequence {
        var rest = message
        while (!fits(rest)) {
            var start = rest.length
            while (start > 0) {
                val before = rest.offsetByCodePoints(start, -1)
                if (!fits(ELLIPSIS + rest.substring(before))) break
                start = before
            }
            val gap = rest.indexOf(' ', start)
            if (gap in start..start + WORD) start = gap + 1
            yield(ELLIPSIS + rest.substring(start).trimStart())
            rest = rest.substring(0, start).trimEnd() + ELLIPSIS
        }
        yield(rest)
    }

    private fun fits(text: String) = text.encodeToByteArray().size <= BYTES_MAX &&
        text.split('\n').sumOf { maxOf(1, (it.length + LINE_LENGTH - 1) / LINE_LENGTH) } <= LINES_MAX
}
