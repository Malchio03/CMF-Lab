package dev.cmflab.core

import kotlin.random.Random

/** A conversation of a messenger. The Android side builds these from notifications. */
interface Chat {
    /** The same for the same conversation, as long as its notification is there. */
    val key: String
    val name: String

    /** The last ones, oldest first, as they should be read. */
    val messages: List<String>
    val canReply: Boolean

    fun reply(text: String): AckResult
}

/**
 * The list of chats and the open chat. [chats] are the present ones, the newest first, and [replies] what the user can
 * answer with.
 */
class MessagesFeature(private val replies: () -> List<String>, random: Random = Random, private val chats: () -> List<Chat>) : Feature {
    private val numbers = mutableMapOf<String, Int>()
    /** A random start: after a restart of the phone app, a number that the watch still shows must not mean somebody else. */
    private var next = random.nextInt(1, 0x10000)

    override fun state(shown: Message.Sync): List<Message>? = when (shown.topic) {
        Topic.MESSAGES -> list()
        Topic.CHAT -> chat(shown.chat)
        else -> null
    }

    override fun run(action: Action): AckResult? {
        if (action !is ReplyAction) return null
        val (_, chat) = numbered().find { it.first == action.chat } ?: return AckResult.NO_TARGET
        return if (chat.canReply) chat.reply(action.text) else AckResult.UNSUPPORTED
    }

    private fun list(): List<Message> {
        val shown = numbered().take(Message.CHATS_MAX)
        return shown.mapIndexed { index, (number, chat) ->
            Message.ChatLine(index, shown.size, number, chat.name.oneLine(), chat.messages.lastOrNull().orEmpty().oneLine())
        }.ifEmpty { listOf(Message.NoChats) }
    }

    private fun chat(number: Int): List<Message> {
        val (_, chat) = numbered().find { it.first == number } ?: return listOf(Message.ChatGone(number))
        val parts = parts(recent(chat.messages))
        val texts = parts.mapIndexed { index, text -> Message.ChatText(number, index, parts.size, text) }
        val quick = if (chat.canReply) replies().filter(String::isNotBlank).take(Message.REPLIES_MAX) else emptyList()
        return texts + Message.Replies(chat.canReply, quick)
    }

    /** Every chat with its number. A chat that went away and comes back is a new one: see "Chats" in the protocol. */
    private fun numbered(): List<Pair<Int, Chat>> {
        val present = chats()
        numbers.keys.retainAll(present.mapTo(mutableSetOf(), Chat::key))
        return present.map { chat -> numbers.getOrPut(chat.key, ::newNumber) to chat }
    }

    private fun newNumber(): Int {
        do {
            next = next % 0xFFFF + 1
        } while (next in numbers.values)
        return next
    }

    /** The newest messages that fit; if not even the last one does, its beginning. */
    private fun recent(messages: List<String>): String {
        var text = messages.lastOrNull().orEmpty().trim()
        if (text.encodeToByteArray().size > SHOWN_MAX) return text.cutToBytes(SHOWN_MAX - ELLIPSIS.encodeToByteArray().size) + ELLIPSIS
        for (message in messages.dropLast(1).asReversed()) {
            val longer = message.trim() + "\n" + text
            if (longer.encodeToByteArray().size > SHOWN_MAX) break
            text = longer
        }
        return text
    }

    private fun parts(text: String): List<String> {
        val first = text.cutToBytes(Message.TEXT_MAX)
        val rest = text.substring(first.length)
        return if (rest.isEmpty()) listOf(first) else listOf(first, rest)
    }

    private fun String.oneLine() = trim().replace(Regex("\\s+"), " ")

    private companion object {
        const val ELLIPSIS = "…"

        /** Two parts, less the bytes that are lost if a character of four bytes does not fit at the end of the first. */
        const val SHOWN_MAX = Message.PARTS_MAX * Message.TEXT_MAX - 3
    }
}
