package dev.cmflab.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows
import java.io.IOException

class RecentChatsTest {
    private var now = 1_000_000_000L
    private val recent = RecentChats { now }
    private val sent = mutableListOf<String>()

    private fun button(chat: String, identity: Any = chat) = ReplyButton(identity) { AckResult.DONE.also { _ -> sent += "$chat: $it" } }

    private fun post(chat: String, vararg messages: ChatMessage, notification: String = chat, button: ReplyButton? = button(chat)) =
        recent.posted(chat, notification, chat, now, messages.toList(), button)

    private fun said(text: String, ago: Long = 0) = ChatMessage(now - ago, text)
    private fun chat(name: String) = recent.all.first { it.name == name }

    @Test
    fun `a chat stays after it was read, and new messages follow the old ones`() {
        post("Ada", said("one", 20), said("two", 10))
        recent.removed("Ada")
        assertEquals(listOf("one", "two"), chat("Ada").messages)
        now += 60_000
        post("Ada", said("three"))
        assertEquals(listOf("one", "two", "three"), chat("Ada").messages)
        assertEquals(AckResult.DONE, chat("Ada").reply("Ok"))
        assertEquals(listOf("Ada: Ok"), sent)
    }

    @Test
    fun `a notification that grows does not repeat its messages, and what was deleted goes away`() {
        val (one, two) = said("one", 20) to said("two", 10)
        post("Ada", one)
        post("Ada", one, two)
        assertEquals(listOf("one", "two"), chat("Ada").messages)
        post("Ada", one, two.copy(text = "deleted"))
        assertEquals(listOf("one", "deleted"), chat("Ada").messages)
    }

    @Test
    fun `an own reply is shown once`() {
        post("Ada", said("one", 20_000))
        recent.removed("Ada")
        chat("Ada").reply("Ok")
        assertEquals(listOf("one", "› Ok"), chat("Ada").messages)
        post("Ada", ChatMessage(now + 900, "› Ok"))
        assertEquals(listOf("one", "› Ok"), chat("Ada").messages)
        now += 60_000
        post("Ada", said("› Ok"))
        assertEquals(listOf("one", "› Ok", "› Ok"), chat("Ada").messages, "said again later")
    }

    @Test
    fun `a notification that names nobody does not rename the chat`() {
        post("Ada", said("one"))
        recent.posted("Ada", "Ada", null, now, listOf(said("› Ok")), button("Ada"))
        assertEquals(listOf("Ada"), recent.all.map(Chat::name))
        recent.posted("new", "new", null, now, listOf(said("› Ok")), null)
        assertTrue(recent.all.any { it.name == "?" })
    }

    @Test
    fun `a reply that failed is not shown as sent`() {
        post("Ada", said("one"), button = ReplyButton("gone") { AckResult.FAILED })
        assertEquals(AckResult.FAILED, chat("Ada").reply("Ok"))
        assertEquals(listOf("one"), chat("Ada").messages)
    }

    @Test
    fun `a button that Android gave to another chat is taken from the first`() {
        post("Ada", said("one"), button = button("Ada", identity = "same"))
        recent.removed("Ada")
        post("Ugo", said("two"), button = button("Ugo", identity = "same"))
        assertFalse(chat("Ada").canReply)
        assertEquals(AckResult.UNSUPPORTED, chat("Ada").reply("secret"))
        assertEquals(AckResult.DONE, chat("Ugo").reply("Ok"))
        assertEquals(listOf("Ugo: Ok"), sent)
    }

    @Test
    fun `one notification for two people makes two chats`() {
        post("Ada", said("one"), notification = "only")
        now++
        post("Ugo", said("two"), notification = "only")
        assertEquals(listOf("Ugo", "Ada"), recent.all.map(Chat::name))
        assertEquals(listOf("one"), chat("Ada").messages)
        now += RecentChats.KEPT_MS
        assertEquals(listOf("Ugo"), recent.all.map(Chat::name), "only the second still has the notification")
    }

    @Test
    fun `a read chat is forgotten after 30 days, an unread one is not`() {
        post("Ada", said("one"))
        post("Ugo", said("two"))
        recent.removed("Ada")
        now += RecentChats.KEPT_MS
        assertEquals(2, recent.all.size)
        now++
        assertEquals(listOf("Ugo"), recent.all.map(Chat::name))
        post("Ugo", said("three"))
        assertEquals(listOf("three"), chat("Ugo").messages, "old messages go too")
        recent.forget()
        assertTrue(recent.all.isEmpty())
    }

    @Test
    fun `an own reply stays although the notification does not have it`() {
        val one = said("one", 20_000)
        post("Ada", one)
        chat("Ada").reply("Ok")
        now += 60_000
        post("Ada", one, said("two"))
        assertEquals(listOf("one", "› Ok", "two"), chat("Ada").messages)
        post("Ada", one, ChatMessage(now - 60_400, "› Ok"), said("two"))
        assertEquals(listOf("one", "› Ok", "two"), chat("Ada").messages, "the messenger's record of it, in whole seconds")
    }

    @Test
    fun `chats survive a restart without their buttons`() {
        post("Ada", said("one", 10), said("due 👍\nrighe", 5))
        now++
        post("Ugo", said("two"))
        val restarted = RecentChats { now }
        restarted.restore(ChatArchive.decode(ChatArchive.encode(recent.saved())))
        assertEquals(recent.saved(), restarted.saved())
        assertEquals(listOf("Ugo", "Ada"), restarted.all.map(Chat::name))
        assertTrue(restarted.all.none(Chat::canReply))
        // Android shows the one that was not read again
        restarted.posted("Ada", "Ada", "Ada", now - 1, listOf(said("due 👍\nrighe", 6)), button("Ada"))
        assertTrue(restarted.all.first { it.name == "Ada" }.canReply)
        now += RecentChats.KEPT_MS + 1
        assertEquals(listOf("Ada"), restarted.saved().map(SavedChat::name))
    }

    @Test
    fun `a damaged archive is refused`() {
        post("Ada", said("one"))
        val bytes = ChatArchive.encode(recent.saved())
        for (size in bytes.indices) assertThrows<IOException> { ChatArchive.decode(bytes.copyOf(size)) }
        assertThrows<IOException> { ChatArchive.decode(bytes + 0) }
        assertThrows<IOException> { ChatArchive.decode(bytes.copyOf().also { it[0] = 9 }) }
        assertThrows<IOException> { ChatArchive.decode(bytes.copyOf().also { it[1] = 0x7F }) }
    }

    @Test
    fun `the memory has limits`() {
        repeat(Message.CHATS_MAX + 3) {
            now++
            post("chat $it", *Array(60) { index -> said("$index", 60L - index) })
        }
        assertEquals(List(Message.CHATS_MAX) { "chat ${Message.CHATS_MAX + 2 - it}" }, recent.all.map(Chat::name))
        assertEquals(List(RecentChats.MESSAGES_MAX) { "${it + 10}" }, recent.all.first().messages)
    }
}
