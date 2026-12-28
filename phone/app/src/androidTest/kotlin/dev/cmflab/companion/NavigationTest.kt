package dev.cmflab.companion

import android.Manifest.permission.ACCESS_COARSE_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.app.Activity
import android.content.Intent
import android.location.Location
import android.location.LocationManager
import android.location.provider.ProviderProperties
import android.os.SystemClock
import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.cmflab.core.Destination
import dev.cmflab.core.Place
import dev.cmflab.core.Progress
import dev.cmflab.core.Travel
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.net.InetAddress
import java.net.ServerSocket
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.concurrent.thread
import kotlin.math.cos

/** On the watch: pair, open Maps, and in the end "Termina" twice. Here: a walk of 300 m to the north and 200 m to the east, with a wrong turn. */
@RunWith(AndroidJUnit4::class)
class NavigationTest : WatchTest() {
    private val locations by lazy { context.getSystemService(LocationManager::class.java) }
    private val requests = CopyOnWriteArrayList<String>()
    private val server = ServerSocket(0, 5, InetAddress.getByName("127.0.0.1"))
    private var activity: Activity? = null

    override fun clean() {
        MapServer.entries.forEach { store.setServer(it, "") }
        server.close()
        locations.removeTestProvider(PROVIDER)
        activity?.finish()
    }

    @Test
    fun theWatchShowsTheWayToTheEnd() {
        for (permission in listOf(ACCESS_FINE_LOCATION, ACCESS_COARSE_LOCATION)) {
            instrumentation.uiAutomation.grantRuntimePermission(context.packageName, permission)
        }
        shell("appops set ${context.packageName} android:mock_location allow")
        locations.addTestProvider(PROVIDER, ProviderProperties.Builder().build())
        locations.setTestProviderEnabled(PROVIDER, true)
        thread { serve() }
        MapServer.entries.forEach { store.setServer(it, "http://127.0.0.1:${server.localPort}") }

        // Android gives the position only to an app that is, or was, on the screen
        activity = instrumentation.startActivitySync(Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        waitUntil("the watch") { WatchService.connection.value == ConnectionStatus.OPEN }
        Thread.sleep(3500) // the finger is on its way to "Map"

        WatchService.go(context, Destination("Test Theatre", at(200, 300)), Travel.FOOT)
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

        assertEquals(1, requests.count { "/routed-foot/" in it })
        assertEquals("one area is enough", 1, requests.count { "/api/interpreter" in it })
        assertTrue(requests.toString(), requests.all { "CMF-Lab-companion/" in it })
        waitUntil("the end of the trip, from the watch") { WatchService.trip.value == null }
        WatchService.go(context, Destination("Test Theatre", at(200, 300)), Travel.FOOT)
        waitUntil("another trip") { WatchService.trip.value != null }
        WatchService.endTrip(context)
        waitUntil("the end of the trip, from the phone") { WatchService.trip.value == null }
    }

    /** Walks to a point, in metres, and tells what the companion makes of it. */
    private fun step(east: Int, north: Int): Progress? {
        val place = at(east, north)
        locations.setTestProviderLocation(PROVIDER, Location(PROVIDER).apply {
            latitude = place.latitude
            longitude = place.longitude
            accuracy = 5f
            time = System.currentTimeMillis()
            elapsedRealtimeNanos = SystemClock.elapsedRealtimeNanos()
        })
        Thread.sleep(600)
        return WatchService.trip.value?.progress
    }

    private fun at(east: Int, north: Int) =
        Place(45 + north / PER_DEGREE, 9 + east / PER_DEGREE / cos(Math.toRadians(45.0)))

    /** In the place of the routing server and of the one with the streets. */
    private fun serve() {
        while (!server.isClosed) {
            val client = try {
                server.accept()
            } catch (_: java.io.IOException) {
                return // closed
            }
            client.use {
                val lines = it.getInputStream().bufferedReader()
                val head = generateSequence(lines::readLine).takeWhile(String::isNotEmpty).joinToString("\n")
                val size = Regex("(?i)content-length: (\\d+)").find(head)?.groupValues?.get(1)?.toInt() ?: 0
                repeat(size) { lines.read() }
                requests += head
                val body = if ("/routed-foot/" in head) ROUTE else STREETS
                it.getOutputStream().write("HTTP/1.1 200 OK\r\nContent-Length: ${body.length}\r\nConnection: close\r\n\r\n$body".encodeToByteArray())
            }
        }
    }

    private companion object {
        const val PROVIDER = LocationManager.FUSED_PROVIDER
        const val PER_DEGREE = 111_194.93
        const val ROUTE = """{"code":"Ok","routes":[{"duration":400,"legs":[{"steps":[
            {"name":"First Street","geometry":"_sqytA_cidPsgD?","maneuver":{"type":"depart"}},
            {"name":"Second Street","geometry":"s{vytA_cidP?_~C","maneuver":{"type":"turn","modifier":"right"}},
            {"name":"","geometry":"s{vytA_bndP??","maneuver":{"type":"arrive"}}]}]}]}"""
        const val STREETS = """{"elements":[
            {"type":"way","tags":{"highway":"residential"},"geometry":[{"lat":44.999,"lon":9},{"lat":45.004,"lon":9}]},
            {"type":"way","tags":{"highway":"primary"},"geometry":[{"lat":45.002698,"lon":8.996},{"lat":45.002698,"lon":9.006}]}]}"""
    }
}
