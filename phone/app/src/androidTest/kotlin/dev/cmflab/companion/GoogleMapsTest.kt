package dev.cmflab.companion

import android.Manifest.permission.ACCESS_BACKGROUND_LOCATION
import android.Manifest.permission.ACCESS_COARSE_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.Manifest.permission.POST_NOTIFICATIONS
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.drawable.Icon
import android.location.LocationManager
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import java.time.LocalTime
import java.util.concurrent.atomic.AtomicInteger

/** On the watch: pair, open Maps, and in the end "Termina" twice. Here: notifications in the form of Google Maps, with made-up streets. */
@RunWith(AndroidJUnit4::class)
class GoogleMapsTest : WatchTest() {
    private val notifications by lazy { context.getSystemService(NotificationManager::class.java) }
    private val town by lazy { TestTown(context.getSystemService(LocationManager::class.java), store) }
    private val ended = AtomicInteger()
    private val maps = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            ended.incrementAndGet()
            notifications.cancel(ID)
        }
    }

    override fun clean() {
        town.close()
        notifications.cancel(ID)
        context.unregisterReceiver(maps)
    }

    @Test
    fun theWatchShowsWhatGoogleMapsSays() {
        // the companion is never on the screen here
        for (permission in listOf(POST_NOTIFICATIONS, ACCESS_FINE_LOCATION, ACCESS_COARSE_LOCATION, ACCESS_BACKGROUND_LOCATION)) {
            instrumentation.uiAutomation.grantRuntimePermission(context.packageName, permission)
        }
        shell("appops set ${context.packageName} android:mock_location allow")
        town.open()
        context.registerReceiver(maps, IntentFilter(ACTION), Context.RECEIVER_NOT_EXPORTED)
        notifications.createNotificationChannel(NotificationChannel(CHANNEL, "Test navigation", NotificationManager.IMPORTANCE_LOW))
        post("250\u00A0m · Turn right onto Second Street", 0) // before the companion was started
        allowNotificationAccess()
        WatchService.startIfWanted(context)
        waitUntil("the watch") { WatchService.connection.value == ConnectionStatus.OPEN }
        repeat(11) { // the finger opens "Map" and takes the first picture
            town.walk(0, 45 + it / 2, heading = 0f)
            Thread.sleep(500)
        }
        post("40\u00A0m · Turn right onto Second Street", 210)
        repeat(5) {
            town.walk(0, 260 + it, heading = 0f)
            Thread.sleep(500)
        }
        assertEquals("one area is enough", 1, town.requests.size)
        post("60\u00A0m · Test Theatre", 700)
        waitUntil("the end, from the watch") { ended.get() > 0 }
        Thread.sleep(1500) // a doubled command would arrive now, and the watch has to see the end
        assertEquals(1, ended.get())
    }

    private fun post(title: String, metres: Int) {
        val end = PendingIntent.getBroadcast(context, ID, Intent(ACTION).setPackage(context.packageName), PendingIntent.FLAG_IMMUTABLE)
        val arrival = LocalTime.now().plusMinutes(12)
        notifications.notify(
            ID,
            Notification.Builder(context, CHANNEL).setSmallIcon(R.drawable.ic_watch).setCategory(Notification.CATEGORY_NAVIGATION)
                .setContentTitle(title).setSubText("Arrive %02d:%02d".format(arrival.hour, arrival.minute)).setProgress(777, metres, false)
                .addAction(Notification.Action.Builder(Icon.createWithResource(context, R.drawable.ic_watch), "Exit navigation", end).build())
                .setOngoing(true).build(),
        )
    }

    private companion object {
        const val ID = 77
        const val CHANNEL = "navigation"
        const val ACTION = "dev.cmflab.companion.TEST_END"
    }
}
