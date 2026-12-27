package dev.cmflab.companion

import android.os.SystemClock
import android.util.Log
import dev.cmflab.core.Area
import dev.cmflab.core.MapSource
import dev.cmflab.core.OpenStreetMap
import dev.cmflab.core.Place
import dev.cmflab.core.Route
import dev.cmflab.core.Street
import dev.cmflab.core.Travel
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.Executor
import java.util.concurrent.Executors

/**
 * The three services behind the map. By default they are the ones volunteers run for everybody, who ask for at most one
 * request a second and a name to recognise the app by. The user can enter others.
 */
enum class MapServer(val standard: String, val label: Int) {
    SEARCH(OpenStreetMap.SEARCH, R.string.server_search),
    ROUTING(OpenStreetMap.ROUTING, R.string.server_routing),
    STREETS(OpenStreetMap.STREETS, R.string.server_streets);

    private val queue = Executors.newSingleThreadExecutor { Thread(it, "map-$name").apply { isDaemon = true } }
    private var last = 0L

    /** With a [form] it is a POST. [done] gets null if there is no answer, and runs on a thread of this server. */
    fun ask(address: String, form: String? = null, done: (String?) -> Unit) = queue.execute {
        Thread.sleep((last + PAUSE_MS - SystemClock.elapsedRealtime()).coerceAtLeast(0))
        val answer = try {
            fetch(address, form)
        } catch (failed: IOException) {
            // not its message, which can hold the address, and so where the user is
            Log.i(TAG, "$name: ${failed.javaClass.simpleName}")
            null
        }
        last = SystemClock.elapsedRealtime()
        done(answer)
    }

    private fun fetch(address: String, form: String?): String {
        val connection = URL(address).openConnection() as? HttpURLConnection ?: throw IOException("not a web address")
        try {
            connection.connectTimeout = CONNECT_MS
            connection.readTimeout = READ_MS
            connection.setRequestProperty("User-Agent", "CMF-Lab-companion/${BuildConfig.VERSION_NAME}")
            if (form != null) {
                connection.doOutput = true
                connection.outputStream.use { it.write(form.encodeToByteArray()) }
            }
            val answer = ByteArrayOutputStream()
            connection.inputStream.use { input ->
                val buffer = ByteArray(64 * 1024)
                while (true) {
                    val size = input.read(buffer)
                    if (size < 0) break
                    if (answer.size() + size > MOST_BYTES) throw IOException("too much")
                    answer.write(buffer, 0, size)
                }
            }
            return answer.toByteArray().decodeToString()
        } finally {
            connection.disconnect()
        }
    }
}

private const val TAG = "MapServer"
private const val PAUSE_MS = 1000L
private const val CONNECT_MS = 10_000
private const val READ_MS = 25_000

/** Several times what a city centre needs. */
private const val MOST_BYTES = 10_000_000

/** Asks the servers the user chose. The answers arrive on [answers]. */
class MapServers(private val store: Store, private val answers: Executor) : MapSource {
    override fun route(from: Place, to: Place, travel: Travel, done: (Route?) -> Unit) {
        MapServer.ROUTING.ask(OpenStreetMap.routeUrl(store.server(MapServer.ROUTING), from, to, travel)) { json ->
            val route = json?.let(OpenStreetMap::route)
            answers.execute { done(route) }
        }
    }

    override fun streets(area: Area, travel: Travel, done: (List<Street>?) -> Unit) {
        val form = OpenStreetMap.streetsForm(area, travel)
        MapServer.STREETS.ask(OpenStreetMap.streetsUrl(store.server(MapServer.STREETS)), form) { json ->
            val streets = json?.let(OpenStreetMap::streets)
            answers.execute { done(streets) }
        }
    }
}
