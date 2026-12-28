package dev.cmflab.core

/** One line of a chat, as it should be read. */
data class ChatMessage(val time: Long, val text: String)

/**
 * The reply button of a notification. Two buttons with an equal [identity] are the same thing to Android, whatever they
 * looked like when they were posted.
 */
class ReplyButton(val identity: Any, val press: (String) -> AckResult)

/** What is kept of a chat. The reply button is not: it belongs to a notification, and cannot be stored. */
data class SavedChat(val key: String, val name: String, val time: Long, val messages: List<ChatMessage>)

/**
 * The chats that had a notification lately, also after they were read. [saved] and [restore] carry them over a restart.
 * [clock] is the time of day in milliseconds, the one that messages carry.
 */
class RecentChats(private val clock: () -> Long) {
    private val chats = mutableListOf<Recent>()

    /** The newest first. */
    val all: List<Chat>
        get() {
            forgetOld()
            return chats.toList()
        }

    /** [notification] tells the notifications of the phone apart, [key] the chats. Without a [name] the last one stays. */
    fun posted(key: String, notification: String, name: String?, time: Long, messages: List<ChatMessage>, button: ReplyButton?) {
        // A messenger can use one notification for one person after the other.
        chats.forEach { if (it.notification == notification) it.notification = null }
        // It can also use one button again. Android then changes what the old one does: it would answer in the new chat.
        chats.forEach { if (button != null && it.key != key && it.button?.identity == button.identity) it.button = null }
        val chat = chats.find { it.key == key } ?: Recent(key).also(chats::add)
        chat.notification = notification
        if (name != null) chat.name = name
        chat.time = maxOf(chat.time, time)
        chat.button = button
        chat.take(messages)
        forgetOld()
    }

    /** The user read the chat, or dismissed its notification. */
    fun removed(notification: String) {
        chats.forEach { if (it.notification == notification) it.notification = null }
    }

    /** Android tells everything anew: what it does not mention has no notification any more. */
    fun allRead() = chats.forEach { it.notification = null }

    fun forget() = chats.clear()

    fun saved(): List<SavedChat> {
        forgetOld()
        return chats.map { SavedChat(it.key, it.name, it.time, it.known) }
    }

    /** Before anything was posted. */
    fun restore(saved: List<SavedChat>) {
        chats.clear()
        saved.mapTo(chats) { old ->
            Recent(old.key).apply {
                name = old.name
                time = old.time
                known = old.messages
            }
        }
        forgetOld()
    }

    private fun forgetOld() {
        val oldest = clock() - KEPT_MS
        chats.removeAll { it.notification == null && it.time < oldest }
        // what the notification still shows stays
        chats.forEach { chat -> if (chat.notification == null) chat.known = chat.known.filter { it.time >= oldest } }
        chats.sortByDescending(Recent::time)
        while (chats.size > Message.CHATS_MAX) chats.removeAt(chats.lastIndex)
    }

    private inner class Recent(override val key: String) : Chat {
        /** Null once it is gone. */
        var notification: String? = null
        var time = 0L
        var button: ReplyButton? = null
        var known = emptyList<ChatMessage>()

        override var name = "?"
        override val messages get() = known.map(ChatMessage::text)
        override val canReply get() = button != null

        /**
         * A notification has the messages since the chat was last read. From its first one on it is right, also about
         * what was deleted; what is older is only known from here. So are the user's own replies, which it may leave out.
         */
        fun take(shown: List<ChatMessage>) {
            val first = shown.minOfOrNull(ChatMessage::time) ?: return
            val oldest = clock() - KEPT_MS
            val missing = known.filter { old ->
                old.time >= oldest && (old.time < first || old.text.startsWith(OWN_MARK)) && shown.none { it.isAgain(old) }
            }
            known = (missing + shown).sortedBy(ChatMessage::time).takeLast(MESSAGES_MAX)
        }

        override fun reply(text: String): AckResult {
            val result = button?.press?.invoke(text) ?: return AckResult.UNSUPPORTED
            if (result == AckResult.DONE) {
                time = clock()
                // the messenger may not show a notification for it
                known = (known + ChatMessage(time, OWN_MARK + text)).takeLast(MESSAGES_MAX)
            }
            return result
        }
    }

    companion object {
        /** Before what the user wrote, from the phone or from the watch. */
        const val OWN_MARK = "› "
        const val KEPT_MS = 30 * 24 * 60 * 60 * 1000L
        const val MESSAGES_MAX = 50

        /** Whether this is the messenger's own record of a reply from here. It stamps it a little later, in whole seconds. */
        private fun ChatMessage.isAgain(old: ChatMessage) =
            text == old.text && text.startsWith(OWN_MARK) && time - old.time in -1000..10_000
    }
}
