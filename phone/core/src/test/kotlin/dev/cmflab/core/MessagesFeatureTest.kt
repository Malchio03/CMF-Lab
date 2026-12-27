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

    private fun list() = checkNotNull(feature.state(Message.Sync(Topic.MESSAGES)))
    private fun number(name: String) = list().filterIsInstance<Message.ChatLine>().first { it.name == name }.chat
    private fun chat(number: Int) = checkNotNull(feature.state(Message.Sync(Topic.CHAT, number)))
    private fun text(number: Int) = chat(number).filterIsInstance<Message.ChatText>().joinToString("") { it.text }

    @Test
    fun `the list has one line for each chat, and says when there is none`() {
        assertEquals(listOf(Message.NoChats), list())
        repeat(6) { chats += FakeChat("chat $it", "old", "two\n lines") }
        val lines = list().map { it as Message.ChatLine }
        assertEquals(List(4) { "chat $it" }, lines.map { it.name })
        assertEquals(listOf(0, 1, 2, 3), lines.map { it.index })
        assertTrue(lines.all { it.count == 4 && it.preview == "two lines" })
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
    fun `the newest messages that fit are shown in order`() {
        chats += FakeChat("Ada", "x".repeat(180), "second", "third")
        assertEquals("second\nthird", text(number("Ada")))
        chats += FakeChat("Ugo", "first", "second")
        assertEquals("first\nsecond", text(number("Ugo")))
        chats += FakeChat("Zoë")
        assertEquals("", text(number("Zoë")))
    }

    @Test
    fun `long texts are cut between characters and always fit the protocol`() {
        for (character in listOf("a", "è", "€", "👍")) for (shift in 0..3) {
            chats.clear()
            chats += FakeChat("Ada", "b".repeat(shift) + character.repeat(200))
            val shown = text(number("Ada"))
            assertTrue(shown.endsWith(character + "…"), shown)
            // encoding cuts what is too long, so nothing may be missing afterwards
            val sent = chat(number("Ada")).map { Message.decode(it.encode()) }
            assertEquals(chat(number("Ada")), sent)
        }
    }
}
