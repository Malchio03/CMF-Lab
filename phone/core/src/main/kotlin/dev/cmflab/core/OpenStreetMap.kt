package dev.cmflab.core

import org.json.JSONException
import org.json.JSONObject
import java.net.URLEncoder
import java.util.Locale

/** How the user travels. [path] is the name of the profile on the routing server, [scale] the metres in a unit of the map. */
enum class Travel(val path: String, val scale: Double) { FOOT("foot", 2.0), BIKE("bike", 3.5), CAR("car", 5.0) }

/** [name] is short enough for the watch; [address] tells places with the same name apart. */
data class Destination(val name: String, val place: Place, val address: String = name)

/** Something to do on the way. It happens at the point number [at] of the route. [exit] is the one of a roundabout, or 0. */
data class Step(val turn: Turn, val street: String, val at: Int, val exit: Int = 0) {
    /** For the watch: the exit and the street. */
    val label get() = listOf(if (exit > 0) "($exit)" else "", street).filter(String::isNotEmpty).joinToString(" ")
}

/** At least two points, and a last step that arrives. */
data class Route(val points: List<Place>, val steps: List<Step>, val seconds: Double)

/** A way from the map. The smaller [rank], the more it matters. [name] can be empty. */
data class Street(val rank: Int, val points: List<Place>, val name: String = "")

/** What to ask the servers and what their answers mean. It does not connect to them. */
object OpenStreetMap {
    const val ATTRIBUTION = "© OpenStreetMap contributors"

    /** The services of the OpenStreetMap community: for light, personal use only. See docs/architecture.md. */
    const val SEARCH = "https://nominatim.openstreetmap.org"
    const val ROUTING = "https://routing.openstreetmap.de"
    const val STREETS = "https://overpass-api.de"

    fun searchUrl(server: String, text: String, language: String) =
        "$server/search?format=jsonv2&limit=5&accept-language=${encoded(language)}&q=${encoded(text)}"

    fun routeUrl(server: String, from: Place, to: Place, travel: Travel): String {
        // a millionth of a degree is 11 cm; Locale.ROOT, because an Italian phone would write a comma
        fun Place.text() = String.format(Locale.ROOT, "%.6f,%.6f", longitude, latitude)
        return "$server/routed-${travel.path}/route/v1/${travel.path}/${from.text()};${to.text()}?overview=false&geometries=polyline6&steps=true"
    }

    fun streetsUrl(server: String) = "$server/api/interpreter"

    /** The body of the request, a form. */
    fun streetsForm(area: Area, travel: Travel): String {
        val box = with(area) { String.format(Locale.ROOT, "%.5f,%.5f,%.5f,%.5f", south, west, north, east) }
        val kinds = RANKS.filterKeys { travel.uses(it) }.keys.joinToString("|")
        // pavements and crossings run beside streets that are drawn already
        return "data=" + encoded("""[out:json][timeout:20];way[highway~"^($kinds)$"][footway!~"^(sidewalk|crossing)$"]($box);out tags geom qt;""")
    }

    /** Null if the answer is not what the server documents. */
    fun places(json: String): List<Destination>? = parse {
        val places = org.json.JSONArray(json)
        List(places.length()) {
            val place = places.getJSONObject(it)
            val address = place.getString("display_name")
            // a house has no name; its address begins with the number and the street
            val name = place.optString("name").ifEmpty { address.split(", ").take(2).joinToString(" ") }
            Destination(name, Place(place.getDouble("lat"), place.getDouble("lon")), address)
        }
    }

    fun route(json: String): Route? = parse {
        val route = JSONObject(json).getJSONArray("routes").getJSONObject(0)
        val points = mutableListOf<Place>()
        val steps = mutableListOf<Step>()
        val legs = route.getJSONArray("legs")
        for (leg in 0 until legs.length()) {
            val list = legs.getJSONObject(leg).getJSONArray("steps")
            for (index in 0 until list.length()) {
                val step = list.getJSONObject(index)
                val shape = polyline(step.getString("geometry"))
                // each step begins where the one before ended, and the last one has the same point twice
                val at = if (points.lastOrNull() == shape.firstOrNull()) points.lastIndex else points.size
                val maneuver = step.getJSONObject("maneuver")
                steps += Step(turn(maneuver), step.optString("name").ifEmpty { step.optString("ref") }, at, maneuver.optInt("exit"))
                for (point in shape) if (point != points.lastOrNull()) points += point
            }
        }
        // the first step says "depart", which is no news to somebody who stands there
        val useful = steps.drop(1).map { it.copy(at = it.at.coerceIn(0, points.lastIndex)) }
        if (points.size < 2 || useful.lastOrNull()?.turn != Turn.ARRIVE) null else Route(points, useful, route.getDouble("duration"))
    }

    fun streets(json: String): List<Street>? = parse {
        val ways = JSONObject(json).getJSONArray("elements")
        (0 until ways.length()).map(ways::getJSONObject).filter { it.has("geometry") }.map { way ->
            val shape = way.getJSONArray("geometry")
            val points = List(shape.length()) { shape.getJSONObject(it).run { Place(getDouble("lat"), getDouble("lon")) } }
            val tags = way.getJSONObject("tags")
            Street(RANKS[tags.getString("highway")] ?: RANKS.values.max(), points, tags.optString("name"))
        }.filter { it.points.size >= 2 }
    }

    private inline fun <T> parse(read: () -> T?): T? = try {
        read()
    } catch (_: JSONException) {
        null
    } catch (_: IllegalArgumentException) {
        null
    }

    /** Google's encoding, with six decimals: differences as groups of five bits, the sign in the lowest one. */
    internal fun polyline(text: String): List<Place> = buildList {
        var at = 0
        fun difference(): Int {
            var value = 0
            var shift = 0
            do {
                require(at < text.length && shift < 32) { "the polyline ends in the middle" }
                val group = text[at++].code - 63
                value = value or (group and 0x1F shl shift)
                shift += 5
            } while (group >= 0x20)
            return if (value and 1 != 0) (value shr 1).inv() else value shr 1
        }
        var latitude = 0
        var longitude = 0
        while (at < text.length) {
            latitude += difference()
            longitude += difference()
            add(Place(latitude / 1e6, longitude / 1e6))
        }
    }

    private fun turn(maneuver: JSONObject): Turn = when (maneuver.getString("type")) {
        "arrive" -> Turn.ARRIVE
        "roundabout", "rotary" -> Turn.ROUNDABOUT
        else -> when (maneuver.optString("modifier")) {
            "sharp left" -> Turn.SHARP_LEFT
            "left" -> Turn.LEFT
            "slight left" -> Turn.SLIGHT_LEFT
            "slight right" -> Turn.SLIGHT_RIGHT
            "right" -> Turn.RIGHT
            "sharp right" -> Turn.SHARP_RIGHT
            "uturn" -> Turn.U_TURN
            else -> Turn.STRAIGHT
        }
    }

    /** What helps to find the way; the area grows with the speed, and so would the answer. */
    private fun Travel.uses(kind: String) = when (this) {
        Travel.FOOT -> true
        Travel.BIKE -> kind != "footway"
        Travel.CAR -> RANKS.getValue(kind) < 2
    }

    private fun encoded(text: String) = URLEncoder.encode(text, "UTF-8")

    private val RANKS = buildMap {
        for (kind in listOf("motorway", "trunk", "primary", "secondary", "tertiary")) {
            put(kind, 0)
            put(kind + "_link", 0)
        }
        for (kind in listOf("unclassified", "residential", "living_street", "pedestrian")) put(kind, 1)
        for (kind in listOf("cycleway", "footway", "path", "track")) put(kind, 2)
    }
}
