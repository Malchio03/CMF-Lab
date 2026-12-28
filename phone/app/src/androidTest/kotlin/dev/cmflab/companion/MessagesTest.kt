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
import android.graphics.drawable.Icon
import androidx.test.ext.junit.runners.AndroidJUnit4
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
        context.unregisterReceiver(messenger)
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
        post(1, "Zoë", "Ci vediamo lì?")
        Thread.sleep(50) // so that their order is certain
        post(2, "Ada", "Hai le chiavi?", "Rispondi!")
        allowNotificationAccess()
        WatchService.startIfWanted(context)
        waitUntil("two replies") { replies.size >= 2 }
        Thread.sleep(500) // a doubled reply would arrive now
        assertEquals(listOf("Zoë: Più tardi", "Zoë: Ok"), replies.toList())
    }

    /** The way messengers do it: MessagingStyle and a button with a text field. */
    private fun post(id: Int, sender: String, vararg texts: String) {
        val intent = Intent(ACTION).setPackage(context.packageName).putExtra("to", sender)
        val pending = PendingIntent.getBroadcast(context, id, intent, PendingIntent.FLAG_MUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val button = Notification.Action.Builder(Icon.createWithResource(context, R.drawable.ic_watch), "Reply", pending)
            .addRemoteInput(RemoteInput.Builder("text").setLabel("Reply").build()).build()
        val style = Notification.MessagingStyle(Person.Builder().setName("Me").build())
        texts.forEach { style.addMessage(it, System.currentTimeMillis(), Person.Builder().setName(sender).build()) }
        notifications.notify(
            sender, id,
            Notification.Builder(context, "chats").setSmallIcon(R.drawable.ic_watch).setStyle(style).addAction(button).build(),
        )
    }

    private companion object {
        const val ACTION = "dev.cmflab.companion.TEST_REPLY"
    }
}
