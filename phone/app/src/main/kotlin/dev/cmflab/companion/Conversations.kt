package dev.cmflab.companion

import android.app.Notification
import android.app.PendingIntent
import android.app.RemoteInput
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.service.notification.StatusBarNotification
import android.util.Log
import androidx.core.app.NotificationCompat.MessagingStyle
import dev.cmflab.core.AckResult
import dev.cmflab.core.Chat

/**
 * The chats behind the notifications of the messengers. Everything comes from what the messenger itself shows to the
 * user, and a reply uses the button of the notification: no private interface, no account, no other access.
 */
class Conversations(private val context: Context, private val onChange: () -> Unit) {
    private val present = mutableMapOf<String, Conversation>()

    /** The newest first. */
    val chats: List<Chat> get() = present.values.sortedByDescending(Conversation::time)

    fun reset(notifications: List<StatusBarNotification>) {
        present.clear()
        notifications.forEach(::add)
        onChange()
    }

    fun posted(notification: StatusBarNotification) {
        if (add(notification)) onChange()
    }

    fun removed(notification: StatusBarNotification) {
        if (present.remove(notification.key) != null) onChange()
    }

    private fun add(posted: StatusBarNotification): Boolean {
        val notification = posted.notification
        // the summary only counts what the other notifications say
        if (posted.packageName !in messengers || notification.flags and Notification.FLAG_GROUP_SUMMARY != 0) return false
        val style = MessagingStyle.extractMessagingStyleFromNotification(notification) ?: return false
        present[posted.key] = Conversation(posted, style)
        return true
    }

    private inner class Conversation(posted: StatusBarNotification, style: MessagingStyle) : Chat {
        val time = posted.postTime
        override val name = (style.conversationTitle ?: posted.notification.extras.getCharSequence(Notification.EXTRA_TITLE) ?: "?").toString()

        // A messenger can use one notification for one person after the other.
        override val key = posted.key + "\n" + (posted.notification.shortcutId ?: name)

        override val messages = style.messages.mapNotNull { message ->
            val sender = message.person?.name
            val text = message.text?.toString() ?: return@mapNotNull null
            when {
                sender == null || sender == style.user.name -> "› $text" // the user's own, from the phone or from here
                style.isGroupConversation -> "$sender: $text"
                else -> text
            }
        }

        private val replyButton = (posted.notification.actions.orEmpty().toList() + Notification.WearableExtender(posted.notification).actions)
            .firstOrNull { it.actionIntent != null && it.remoteInputs.orEmpty().any(RemoteInput::getAllowFreeFormInput) }

        override val canReply = replyButton != null

        override fun reply(text: String): AckResult {
            val button = replyButton ?: return AckResult.UNSUPPORTED
            val fields = button.remoteInputs.filter(RemoteInput::getAllowFreeFormInput)
            val filled = Intent()
            RemoteInput.addResultsToIntent(fields.toTypedArray(), filled, Bundle().apply { fields.forEach { putCharSequence(it.resultKey, text) } })
            RemoteInput.setResultsSource(filled, RemoteInput.SOURCE_FREE_FORM_INPUT)
            return try {
                button.actionIntent.send(context, 0, filled)
                AckResult.DONE
            } catch (canceled: PendingIntent.CanceledException) {
                Log.i("Conversations", "the messenger withdrew the reply button", canceled)
                AckResult.FAILED
            }
        }
    }
}
