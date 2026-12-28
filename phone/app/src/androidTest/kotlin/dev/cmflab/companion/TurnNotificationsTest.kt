package dev.cmflab.companion

import android.Manifest.permission.POST_NOTIFICATIONS
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.os.ParcelFileDescriptor.AutoCloseInputStream
import android.service.notification.StatusBarNotification
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/** Without a watch and without [WatchService]: notifications in the form of Google Maps go in, those for the watch come out. */
@RunWith(AndroidJUnit4::class)
class TurnNotificationsTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext
    private val store = Store(context)
    private val manager = context.getSystemService(NotificationManager::class.java)
    private val listener = NotificationAccess.component(context).flattenToString()

    @Before
    fun prepare() {
        WatchService.stop(context)
        instrumentation.uiAutomation.grantRuntimePermission(context.packageName, POST_NOTIFICATIONS)
        manager.createNotificationChannel(NotificationChannel(CHANNEL, "Test navigation", NotificationManager.IMPORTANCE_LOW))
        shell("cmd notification allow_listener $listener")
    }

    @After
    fun finish() {
        store.turnAlerts = false
        manager.cancel(MAPS)
        manager.cancel(TurnNotifications.NOTIFICATION)
    }

    @Test
    fun aTurnBecomesANotification() {
        store.turnAlerts = true
        maps("250\u00A0m · Turn right onto Second Street")
        val first = waitFor("250 m")
        assertEquals("Turn right onto Second Street", first.notification.extras.getString(Notification.EXTRA_TEXT))
        assertFalse("watches do not get permanent ones", first.isOngoing)
        val channel = manager.getNotificationChannel(first.notification.channelId)
        assertEquals(NotificationManager.IMPORTANCE_DEFAULT, channel.importance)
        assertNull("Maps speaks on the phone", channel.sound)

        maps("240\u00A0m · Turn right onto Second Street")
        Thread.sleep(1500)
        assertEquals("nothing new", first.postTime, alert()?.postTime)

        maps("40\u00A0m · Turn right onto Second Street")
        assertTrue(waitFor("40 m").postTime > first.postTime)
        manager.cancel(MAPS)
        waitUntil("the end of the trip") { alert() == null }
    }

    @Test
    fun nothingComesUnlessTheUserWantsIt() {
        store.turnAlerts = false
        maps("250\u00A0m · Turn right onto Second Street")
        Thread.sleep(2000)
        assertNull(alert())
    }

    @Test
    fun theExampleIsShown() {
        TurnNotifications.tryOut(context)
        waitFor("40 m")
    }

    private fun alert(): StatusBarNotification? = manager.activeNotifications.find { it.id == TurnNotifications.NOTIFICATION }

    private fun waitFor(title: String): StatusBarNotification {
        fun shown() = alert()?.takeIf { it.notification.extras.getString(Notification.EXTRA_TITLE) == title }
        waitUntil(title) { shown() != null }
        return checkNotNull(shown())
    }

    private fun maps(title: String) = manager.notify(
        MAPS,
        Notification.Builder(context, CHANNEL).setSmallIcon(R.drawable.ic_watch).setCategory(Notification.CATEGORY_NAVIGATION)
            .setContentTitle(title).setOngoing(true).build(),
    )

    private fun waitUntil(what: String, condition: () -> Boolean) {
        val end = System.currentTimeMillis() + 15_000
        while (!condition() && System.currentTimeMillis() < end) Thread.sleep(50)
        assertTrue("waited in vain for $what", condition())
    }

    private fun shell(command: String) =
        AutoCloseInputStream(instrumentation.uiAutomation.executeShellCommand(command)).use { it.readBytes() }

    private companion object {
        const val MAPS = 78
        const val CHANNEL = "navigation"
    }
}
