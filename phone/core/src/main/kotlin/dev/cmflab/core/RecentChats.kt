package dev.cmflab.core

/** One line of a chat, as it should be read. */
data class ChatMessage(val time: Long, val text: String)

/**
 * The reply button of a notification. Two buttons with an equal [identity] are the same thing to Android, whatever they
 * looked like when they were posted.
 */
class ReplyButton(val identity: Any, val press: (String) -> AckResult)

/**
 * The chats that had a notification lately, also after they were read. Only in memory: a restart begins with nothing.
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
        chat.time = time
        chat.button = button
        chat.take(messages)
        forgetOld()
    }

    /** The user read the chat, or dismissed its notification. */
    fun removed(notification: String) {
        chats.forEach { if (it.notification == notification) it.notification = null }
    }

    fun forget() = chats.clear()

    private fun forgetOld() {
        val oldest = clock() - KEPT_MS
        chats.removeAll { it.notification == null && it.time < oldest }
        chats.sortByDescending(Recent::time)
        while (chats.size > Message.CHATS_MAX) chats.removeAt(chats.lastIndex)
    }

    private inner class Recent(override val key: String) : Chat {
        /** Null once it is gone. */
        var notification: String? = null
        var time = 0L
        var button: ReplyButton? = null
        private var known = emptyList<ChatMessage>()

        override var name = "?"
        override val messages get() = known.map(ChatMessage::text)
        override val canReply get() = button != null

        /**
         * A notification has the messages since the chat was last read. From its first one on it is right, also about
         * what was deleted; what is older is only known from here.
         */
        fun take(shown: List<ChatMessage>) {
            val first = shown.minOfOrNull(ChatMessage::time) ?: return
            val oldest = clock() - KEPT_MS
            val older = known.filter { old -> old.time in oldest..<first && shown.none { it.isAgain(old) } }
            known = (older + shown).takeLast(MESSAGES_MAX)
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
        const val KEPT_MS = 24 * 60 * 60 * 1000L
        const val MESSAGES_MAX = 50

        /** Whether this is the messenger's own record of a reply from here. It stamps it a little later. */
        private fun ChatMessage.isAgain(old: ChatMessage) =
            text == old.text && text.startsWith(OWN_MARK) && time - old.time in 0..10_000
    }
}
