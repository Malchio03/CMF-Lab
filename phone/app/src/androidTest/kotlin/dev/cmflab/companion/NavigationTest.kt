package dev.cmflab.companion

import android.Manifest.permission.ACCESS_COARSE_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.app.Activity
import android.content.Intent
import android.location.LocationManager
import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.cmflab.core.Destination
import dev.cmflab.core.Progress
import dev.cmflab.core.Travel
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** On the watch: pair, open Maps, and in the end "Termina" twice. Here: a walk of 300 m to the north and 200 m to the east, with a wrong turn. */
@RunWith(AndroidJUnit4::class)
class NavigationTest : WatchTest() {
    private val town by lazy { TestTown(context.getSystemService(LocationManager::class.java), store) }
    private var activity: Activity? = null

    override fun clean() {
        town.close()
        activity?.finish()
    }

    @Test
    fun theWatchShowsTheWayToTheEnd() {
        for (permission in listOf(ACCESS_FINE_LOCATION, ACCESS_COARSE_LOCATION)) {
            instrumentation.uiAutomation.grantRuntimePermission(context.packageName, permission)
        }
        shell("appops set ${context.packageName} android:mock_location allow")
        town.open()

        // Android gives the position only to an app that is, or was, on the screen
        activity = instrumentation.startActivitySync(Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        waitUntil("the watch") { WatchService.connection.value == ConnectionStatus.OPEN }
        Thread.sleep(3500) // the finger is on its way to "Map"

        WatchService.go(context, Destination("Test Theatre", town.at(200, 300)), Travel.FOOT)
        waitUntil("the trip") { WatchService.trip.value?.progress == Progress.SEARCHING }
        waitUntil("the way") { step(0, 0) == Progress.UNDERWAY }
        listOf(40, 80, 120).forEach { step(0, it) }
        waitUntil("the wrong turn to be noticed") { step(100, 120) == Progress.OFF_ROUTE }
        waitUntil("the way back to it") { step(0, 160) == Progress.UNDERWAY }
        listOf(200, 240, 280, 300).forEach { step(0, it) }
        listOf(40, 80, 120, 160).forEach { step(it, 300) }
        waitUntil("the arrival") { step(200, 300) == Progress.ARRIVED }
        // here everything follows so fast that an announcement can cut the one before it short, but not the last
        waitUntil("the voice") { Voice.finished > 0 }

        assertEquals(1, town.requests.count { "/routed-foot/" in it })
        assertEquals("one area is enough", 1, town.requests.count { "/api/interpreter" in it })
        assertTrue(town.requests.toString(), town.requests.all { "CMF-Lab-companion/" in it })
        waitUntil("the end of the trip, from the watch") { WatchService.trip.value == null }
        WatchService.go(context, Destination("Test Theatre", town.at(200, 300)), Travel.FOOT)
        waitUntil("another trip") { WatchService.trip.value != null }
        WatchService.endTrip(context)
        waitUntil("the end of the trip, from the phone") { WatchService.trip.value == null }
    }

    /** Walks to a point, in metres, and tells what the companion makes of it. */
    private fun step(east: Int, north: Int): Progress? {
        town.walk(east, north)
        Thread.sleep(600)
        return WatchService.trip.value?.progress
    }
}
