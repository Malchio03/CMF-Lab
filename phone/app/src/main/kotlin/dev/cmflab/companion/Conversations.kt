package dev.cmflab.companion

import android.app.Notification
import android.app.PendingIntent
import android.app.RemoteInput
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.service.notification.StatusBarNotification
import android.util.Log
import androidx.core.app.NotificationCompat.MessagingStyle
import dev.cmflab.core.AckResult
import dev.cmflab.core.Chat
import dev.cmflab.core.ChatMessage
import dev.cmflab.core.RecentChats
import dev.cmflab.core.ReplyButton

/**
 * The chats behind the notifications of the messengers. Everything comes from what the messenger itself shows to the
 * user, and a reply uses the button of the notification: no private interface, no account, no other access.
 *
 * They are kept for the next start, unless the user turned the messages off. All calls come on the thread of [handler].
 */
class Conversations(
    private val context: Context,
    private val store: Store,
    private val handler: Handler,
    /** The messenger's name for the chat behind a notification, by the notification's key. */
    private val label: (String) -> String?,
    private val onChange: () -> Unit,
) {
    private val recent = RecentChats(System::currentTimeMillis)
    private val file = ChatFile(context, store)
    private val save = Runnable { file.write(recent.saved()) }

    /** The newest first. */
    val chats: List<Chat> get() = recent.all

    fun start() {
        if (!store.showMessages) return file.delete()
        recent.restore(file.read())
        saveSoon() // without what became too old
    }

    fun stop() {
        if (!handler.hasCallbacks(save)) return
        handler.removeCallbacks(save)
        save.run()
    }

    /** These are all the notifications there are. */
    fun present(notifications: List<StatusBarNotification>) {
        recent.allRead()
        notifications.forEach(::add)
        onChange()
    }

    /** Also what is on disk. */
    fun forget() {
        handler.removeCallbacks(save)
        recent.forget()
        file.delete()
        onChange()
    }

    /** Several changes often come together, and each time everything is written. */
    private fun saveSoon() {
        if (!handler.hasCallbacks(save)) handler.postDelayed(save, SAVE_DELAY_MS)
    }

    fun posted(notification: StatusBarNotification) {
        if (add(notification)) onChange()
    }

    /** The chat stays on the watch: it was only read. */
    fun removed(notification: StatusBarNotification) = recent.removed(notification.key)

    private fun add(posted: StatusBarNotification): Boolean {
        val notification = posted.notification
        // the summary only counts what the other notifications say
        if (posted.packageName !in messengers || notification.flags and Notification.FLAG_GROUP_SUMMARY != 0) return false
        val style = MessagingStyle.extractMessagingStyleFromNotification(notification) ?: return false
        if (!store.showMessages) return false
        val name = label(posted.key) ?: (style.conversationTitle ?: other(style))?.toString()
        // The shortcut is the messenger's own name for the chat. Without one, only the same notification is the same chat.
        val chat = notification.shortcutId?.let { "${posted.user}\n${posted.packageName}\n$it" } ?: "${posted.key}\n${name.orEmpty()}"
        recent.posted(chat, posted.key, name, posted.postTime, messages(style), replyButton(notification))
        saveSoon()
        return true
    }

    /** The other person in a chat of two. The title is no help: it names who wrote last, and that can be the user. */
    private fun other(style: MessagingStyle) = style.messages.asReversed().firstNotNullOfOrNull { message ->
        message.person?.name?.takeIf { it.toString() != style.user.name?.toString() }
    }

    private fun messages(style: MessagingStyle) = style.messages.mapNotNull { message ->
        val sender = message.person?.name
        val text = message.text?.toString() ?: return@mapNotNull null
        val line = when {
            sender == null || sender.toString() == style.user.name?.toString() -> RecentChats.OWN_MARK + text
            style.isGroupConversation -> "$sender: $text"
            else -> text
        }
        ChatMessage(message.timestamp, line)
    }

    private fun replyButton(notification: Notification): ReplyButton? {
        val button = (notification.actions.orEmpty().toList() + Notification.WearableExtender(notification).actions)
            .firstOrNull { it.actionIntent != null && it.remoteInputs.orEmpty().any(RemoteInput::getAllowFreeFormInput) } ?: return null
        return ReplyButton(button.actionIntent) { text -> press(button, text) }
    }

    private fun press(button: Notification.Action, text: String): AckResult {
        val fields = button.remoteInputs.filter(RemoteInput::getAllowFreeFormInput)
        val filled = Intent()
        RemoteInput.addResultsToIntent(fields.toTypedArray(), filled, Bundle().apply { fields.forEach { putCharSequence(it.resultKey, text) } })
        RemoteInput.setResultsSource(filled, RemoteInput.SOURCE_FREE_FORM_INPUT)
        return try {
            button.actionIntent.send(context, 0, filled)
            saveSoon()
            AckResult.DONE
        } catch (canceled: PendingIntent.CanceledException) {
            Log.i("Conversations", "the messenger withdrew the reply button", canceled)
            AckResult.FAILED
        }
    }

    private companion object {
        const val SAVE_DELAY_MS = 2000L
    }
}
