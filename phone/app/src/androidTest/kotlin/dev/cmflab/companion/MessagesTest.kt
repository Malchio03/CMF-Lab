package dev.cmflab.companion

import android.Manifest.permission.POST_NOTIFICATIONS
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Person
import android.app.RemoteInput
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ShortcutInfo
import android.content.pm.ShortcutManager
import android.graphics.drawable.Icon
import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.cmflab.core.ChatMessage
import dev.cmflab.core.SavedChat
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CopyOnWriteArrayList

/** On the watch: pair, open WhatsApp, the second chat, the third quick reply, then one that is typed after the chat was read. */
@RunWith(AndroidJUnit4::class)
class MessagesTest : WatchTest() {
    private val notifications by lazy { context.getSystemService(NotificationManager::class.java) }
    private val replies = CopyOnWriteArrayList<String>()
    private val messenger = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            replies += intent.getStringExtra("to") + ": " + RemoteInput.getResultsFromIntent(intent)?.getCharSequence("text")
            notifications.cancel("Zoë", 1) // as when the user reads it on the phone
        }
    }

    override fun clean() {
        notifications.cancelAll()
        context.getSystemService(ShortcutManager::class.java).removeAllDynamicShortcuts()
        context.unregisterReceiver(messenger)
        ChatFile(context, store).delete()
    }

    @Test
    fun repliesFromTheWatchReachTheRightChat() {
        instrumentation.uiAutomation.grantRuntimePermission(context.packageName, POST_NOTIFICATIONS)
        context.registerReceiver(messenger, IntentFilter(ACTION), Context.RECEIVER_NOT_EXPORTED)
        notifications.createNotificationChannel(NotificationChannel("chats", "Test chats", NotificationManager.IMPORTANCE_LOW))
        store.apply {
            showMessages = true
            quickReplies = listOf("Yes", "No", "Più tardi", "Bye")
        }
        // from before the companion was started
        val yesterday = System.currentTimeMillis() - 86_400_000
        ChatFile(context, store).write(listOf(SavedChat("old", "Bruno", yesterday, listOf(ChatMessage(yesterday, "A domani")))))
        // scripts/e2e-android checks the names that the watch gets: this one is only in the shortcut
        val shortcut = ShortcutInfo.Builder(context, "chat-1").setShortLabel("Zoë B.").setLongLived(true)
            .setIntent(Intent(Intent.ACTION_VIEW).setPackage(context.packageName)).build()
        context.getSystemService(ShortcutManager::class.java).pushDynamicShortcut(shortcut)
        post(1, "Zoë", "Ci vediamo lì?", shortcut = shortcut.id)
        Thread.sleep(50) // so that their order is certain
        post(2, "Ada", "Hai le chiavi?", "$OWN Sì") // Android then puts "Me" in the title
        allowNotificationAccess()
        WatchService.startIfWanted(context)
        waitUntil("three replies") { replies.size >= 3 }
        Thread.sleep(500) // a doubled reply would arrive now
        assertEquals(listOf("Zoë: Più tardi", "Zoë: Ok", "Zoë: ❤\uFE0F"), replies.toList())
        waitUntil("the saved chats") {
            ChatFile(context, store).read().any { it.name == "Zoë B." && it.messages.map(ChatMessage::text).takeLast(3) == listOf("› Più tardi", "› Ok", "› ❤\uFE0F") }
        }
    }

    /** The way messengers do it: MessagingStyle and a button with a text field. */
    private fun post(id: Int, sender: String, vararg texts: String, shortcut: String? = null) {
        val intent = Intent(ACTION).setPackage(context.packageName).putExtra("to", sender)
        val pending = PendingIntent.getBroadcast(context, id, intent, PendingIntent.FLAG_MUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val button = Notification.Action.Builder(Icon.createWithResource(context, R.drawable.ic_watch), "Reply", pending)
            .addRemoteInput(RemoteInput.Builder("text").setLabel("Reply").build()).build()
        val style = Notification.MessagingStyle(Person.Builder().setName("Me").build())
        texts.forEach { text ->
            val person = if (text.startsWith(OWN)) null else Person.Builder().setName(sender).build()
            style.addMessage(text.removePrefix(OWN).trim(), System.currentTimeMillis(), person)
        }
        notifications.notify(
            sender, id,
            Notification.Builder(context, "chats").setSmallIcon(R.drawable.ic_watch).setStyle(style).addAction(button)
                .setShortcutId(shortcut).build(),
        )
    }

    private companion object {
        const val OWN = "me:"
        const val ACTION = "dev.cmflab.companion.TEST_REPLY"
    }
}
