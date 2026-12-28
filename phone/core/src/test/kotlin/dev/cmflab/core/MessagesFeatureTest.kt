package dev.cmflab.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNotEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class MessagesFeatureTest {
    private class FakeChat(override val name: String, vararg messages: String, override val canReply: Boolean = true) : Chat {
        override val key = name
        override val messages = messages.toList()
        val sent = mutableListOf<String>()
        override fun reply(text: String) = AckResult.DONE.also { sent += text }
    }

    private val chats = mutableListOf<FakeChat>()
    private val feature = MessagesFeature({ listOf("Sì", "No") }) { chats }

    private fun list(page: Int = 0) = checkNotNull(feature.state(Message.Sync(Topic.MESSAGES, page = page)))
    private fun number(name: String) = list().filterIsInstance<Message.ChatLine>().first { it.name == name }.chat
    private fun chat(number: Int, page: Int = 0) = checkNotNull(feature.state(Message.Sync(Topic.CHAT, number, page = page)))

    /** The text of every page, the newest first. */
    private fun pages(name: String): List<String> {
        val number = number(name)
        val count = chat(number).filterIsInstance<Message.ChatText>().first().pages
        return List(count) { page ->
            val parts = chat(number, page).filterIsInstance<Message.ChatText>()
            assertTrue(parts.all { it.page == page && it.pages == count })
            parts.joinToString("") { it.text }
        }
    }

    @Test
    fun `the list has one line for each chat, and says when there is none`() {
        assertEquals(listOf(Message.NoChats), list())
        repeat(6) { chats += FakeChat("chat $it", "old", "two\n lines") }
        val lines = list().map { it as Message.ChatLine }
        assertEquals(List(4) { "chat $it" }, lines.map { it.name })
        assertEquals(listOf(0, 1, 2, 3), lines.map { it.index })
        assertTrue(lines.all { it.count == 6 && it.preview == "two lines" })
        assertEquals(listOf(4, 5), list(1).map { (it as Message.ChatLine).index })
        assertEquals(list(1), list(7), "the last page, if the one that was asked for is gone")
    }

    @Test
    fun `a number never moves to another chat`() {
        chats += FakeChat("Ada", "one")
        val ada = number("Ada")
        chats.add(0, FakeChat("Ugo", "two"))
        assertEquals(ada, number("Ada"))
        chats.removeIf { it.name == "Ada" }
        chats += FakeChat("Zoë", "three")
        assertNotEquals(ada, number("Zoë"))
        assertEquals(listOf(Message.ChatGone(ada)), chat(ada))
        assertEquals(AckResult.NO_TARGET, feature.run(ReplyAction(ada, "Sì")))
        chats += FakeChat("Ada", "again")
        assertNotEquals(ada, number("Ada"))
        assertTrue(chats.all { it.sent.isEmpty() })
    }

    @Test
    fun `a reply reaches its chat only`() {
        chats += listOf(FakeChat("Ada", "one"), FakeChat("Ugo", "two"), FakeChat("News", "three", canReply = false))
        assertEquals(AckResult.DONE, feature.run(ReplyAction(number("Ugo"), "No")))
        assertEquals(listOf(emptyList(), listOf("No"), emptyList()), chats.map { it.sent.toList() })
        assertEquals(AckResult.UNSUPPORTED, feature.run(ReplyAction(number("News"), "No")))
        assertEquals(Message.Replies(false, emptyList()), chat(number("News")).last())
        assertEquals(Message.Replies(true, listOf("Sì", "No")), chat(number("Ugo")).last())
    }

    @Test
    fun `old signs are sent as coloured emoji`() {
        chats += FakeChat("Ada", "one")
        for (text in listOf("Ok 👍❤", "❤\uFE0F ☀!", "✌\uD83C\uDFFD ✌")) feature.run(ReplyAction(number("Ada"), text))
        assertEquals(listOf("Ok 👍❤\uFE0F", "❤\uFE0F ☀\uFE0F!", "✌\uD83C\uDFFD ✌\uFE0F"), chats.single().sent)
    }

    @Test
    fun `the newest messages are on the first page, the older ones follow`() {
        chats += FakeChat("Ada", "x".repeat(150), "second", "third")
        assertEquals(listOf("second\nthird", "x".repeat(150)), pages("Ada"))
        chats += FakeChat("Ugo", "first", " ", "second")
        assertEquals(listOf("first\nsecond"), pages("Ugo"))
        chats += FakeChat("Zoë")
        assertEquals(listOf(""), pages("Zoë"))
        chats += FakeChat("News", *Array(20) { "$it" })
        assertEquals((11..19).joinToString("\n"), pages("News").first(), "nine lines fit on the watch")
    }

    @Test
    fun `a long message is cut between words and nothing is lost`() {
        val words = List(120) { "parola$it" }
        chats += FakeChat("Ada", words.joinToString(" "))
        val read = pages("Ada").asReversed().joinToString(" ") { it.removePrefix("…").removeSuffix("…") }
        assertEquals(words, read.split(" "))
    }

    @Test
    fun `very long chats end at the last page`() {
        chats += FakeChat("Ada", "parola ".repeat(5000))
        assertEquals(Message.PAGES_MAX, pages("Ada").size)
        assertEquals(chat(number("Ada"), Message.PAGES_MAX - 1), chat(number("Ada"), 255))
    }

    @Test
    fun `texts are cut between characters and always fit the protocol`() {
        for (character in listOf("a", "è", "€", "👍")) for (shift in 0..3) {
            chats.clear()
            chats += FakeChat("Ada", "b".repeat(shift) + character.repeat(200))
            val number = number("Ada")
            val read = pages("Ada").asReversed().joinToString("") { it.replace("…", "") }
            assertEquals("b".repeat(shift) + character.repeat(200), read)
            for (page in pages("Ada").indices) {
                // encoding cuts what is too long, so nothing may be missing afterwards
                assertEquals(chat(number, page), chat(number, page).map { Message.decode(it.encode()) })
                assertTrue(chat(number, page).size <= 4)
            }
        }
    }
}
