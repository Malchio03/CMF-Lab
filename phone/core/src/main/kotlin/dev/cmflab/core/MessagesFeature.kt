package dev.cmflab.core

import kotlin.random.Random

/** A conversation of a messenger. */
interface Chat {
    /** The same for the same conversation. */
    val key: String
    val name: String

    /** Those that are known, oldest first, as they should be read. */
    val messages: List<String>
    val canReply: Boolean

    fun reply(text: String): AckResult
}

/**
 * The list of chats and the open chat. [chats] are those to show, the newest first, and [replies] what the user can
 * answer with.
 */
class MessagesFeature(private val replies: () -> List<String>, random: Random = Random, private val chats: () -> List<Chat>) : Feature {
    private val numbers = mutableMapOf<String, Int>()
    /** A random start: after a restart of the phone app, a number that the watch still shows must not mean somebody else. */
    private var next = random.nextInt(1, 0x10000)

    override fun state(shown: Message.Sync): List<Message>? = when (shown.topic) {
        Topic.MESSAGES -> list(shown.page)
        Topic.CHAT -> chat(shown.chat, shown.page)
        else -> null
    }

    override fun run(action: Action): AckResult? {
        if (action !is ReplyAction) return null
        val (_, chat) = numbered().find { it.first == action.chat } ?: return AckResult.NO_TARGET
        return if (chat.canReply) chat.reply(action.text.withColouredEmoji()) else AckResult.UNSUPPORTED
    }

    private fun list(page: Int): List<Message> {
        val chats = numbered().take(Message.CHATS_MAX)
        val lines = chats.mapIndexed { index, (number, chat) ->
            Message.ChatLine(index, chats.size, number, chat.name.oneLine(), chat.messages.lastOrNull().orEmpty().oneLine())
        }
        val pages = lines.chunked(Message.CHATS_ON_PAGE)
        return pages.getOrNull(page) ?: pages.lastOrNull() ?: listOf(Message.NoChats)
    }

    private fun chat(number: Int, page: Int): List<Message> {
        val (_, chat) = numbered().find { it.first == number } ?: return listOf(Message.ChatGone(number))
        val pages = TextPages.of(chat.messages)
        val shown = page.coerceAtMost(pages.lastIndex)
        val parts = TextPages.parts(pages[shown])
        val texts = parts.mapIndexed { index, text -> Message.ChatText(number, shown, pages.size, index, parts.size, text) }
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

    /** These are old signs that a messenger may show in black and white, unless U+FE0F or a skin colour follows. */
    private fun String.withColouredEmoji() = replace(Regex("[❤✌☀](?![\\uFE0F\\x{1F3FB}-\\x{1F3FF}])"), "$0\uFE0F")

    private fun String.oneLine() = trim().replace(Regex("\\s+"), " ")
}
