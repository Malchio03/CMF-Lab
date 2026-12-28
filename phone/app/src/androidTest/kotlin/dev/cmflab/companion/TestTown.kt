package dev.cmflab.companion

import android.location.Location
import android.location.LocationManager
import android.location.provider.ProviderProperties
import android.os.SystemClock
import dev.cmflab.core.Place
import java.net.InetAddress
import java.net.ServerSocket
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.concurrent.thread
import kotlin.math.cos

/** A made-up town: a GPS that says what the test wants, and the servers for its route and its streets. */
class TestTown(private val locations: LocationManager, private val store: Store) {
    /** The heads of all requests so far. */
    val requests = CopyOnWriteArrayList<String>()
    private val server = ServerSocket(0, 5, InetAddress.getByName("127.0.0.1"))

    fun open() {
        locations.addTestProvider(PROVIDER, ProviderProperties.Builder().build())
        locations.setTestProviderEnabled(PROVIDER, true)
        thread { serve() }
        MapServer.entries.forEach { store.setServer(it, "http://127.0.0.1:${server.localPort}") }
    }

    fun close() {
        MapServer.entries.forEach { store.setServer(it, "") }
        server.close()
        locations.removeTestProvider(PROVIDER)
    }

    /** Metres from the start. */
    fun at(east: Int, north: Int) = Place(45 + north / PER_DEGREE, 9 + east / PER_DEGREE / cos(Math.toRadians(45.0)))

    fun walk(east: Int, north: Int, heading: Float? = null) {
        val place = at(east, north)
        locations.setTestProviderLocation(PROVIDER, Location(PROVIDER).apply {
            latitude = place.latitude
            longitude = place.longitude
            accuracy = 5f
            if (heading != null) {
                bearing = heading
                speed = 1.4f
            }
            time = System.currentTimeMillis()
            elapsedRealtimeNanos = SystemClock.elapsedRealtimeNanos()
        })
    }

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

        /** They cross 300 m north of the start. */
        const val STREETS = """{"elements":[
            {"type":"way","tags":{"highway":"residential","name":"First Street"},"geometry":[{"lat":44.999,"lon":9},{"lat":45.002698,"lon":9},{"lat":45.004,"lon":9}]},
            {"type":"way","tags":{"highway":"primary","name":"Second Street"},"geometry":[{"lat":45.002698,"lon":8.996},{"lat":45.002698,"lon":9},{"lat":45.002698,"lon":9.006}]}]}"""
    }
}
