package dev.cmflab.core

import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.roundToInt

/** A made-up town at the equator, where a metre is the same in both directions. */
val start = Place(0.0, 0.0)

fun at(east: Number, north: Number) = Place(north.toDouble() / 111_194.93, east.toDouble() / 111_194.93)

/** An answer of the routing server. Each step: type, modifier, street, and its points. */
fun routeJson(vararg steps: Array<Any>, seconds: Int = 600): String = JSONObject().put("code", "Ok").put(
    "routes",
    JSONArray().put(
        JSONObject().put("duration", seconds).put(
            "legs",
            JSONArray().put(
                JSONObject().put("steps", JSONArray(steps.map { (type, modifier, street, points) ->
                    @Suppress("UNCHECKED_CAST")
                    JSONObject().put("name", street).put("geometry", polyline6(points as List<Place>))
                        .put("maneuver", JSONObject().put("type", type).put("modifier", modifier))
                })),
            ),
        ),
    ),
).toString()

/** 300 m north, then 200 m east. */
fun corner() = checkNotNull(OpenStreetMap.route(routeJson(
    arrayOf("depart", "", "First Street", listOf(start, at(0, 150), at(0, 300))),
    arrayOf("turn", "right", "Second Street", listOf(at(0, 300), at(200, 300))),
    arrayOf("arrive", "", "", listOf(at(200, 300), at(200, 300))),
)))

private fun polyline6(points: List<Place>) = buildString {
    var before = 0 to 0
    for (point in points) {
        val now = (point.latitude * 1e6).roundToInt() to (point.longitude * 1e6).roundToInt()
        for (difference in listOf(now.first - before.first, now.second - before.second)) {
            var value = if (difference < 0) (difference shl 1).inv() else difference shl 1
            while (value >= 0x20) {
                append(((value and 0x1F or 0x20) + 63).toChar())
                value = value shr 5
            }
            append((value + 63).toChar())
        }
        before = now
    }
}
