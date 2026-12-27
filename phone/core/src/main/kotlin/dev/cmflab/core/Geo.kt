package dev.cmflab.core

import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

/** Degrees, as GPS and OpenStreetMap use them. */
data class Place(val latitude: Double, val longitude: Double)

/** Metres on a flat plane: x to the east, y to the north. */
data class Metres(val x: Double, val y: Double) {
    operator fun plus(other: Metres) = Metres(x + other.x, y + other.y)
    operator fun minus(other: Metres) = Metres(x - other.x, y - other.y)
    operator fun times(factor: Double) = Metres(x * factor, y * factor)
    fun dot(other: Metres) = x * other.x + y * other.y
    val length get() = hypot(x, y)
}

/**
 * Treats the surroundings of [origin] as flat. At walking or city distances the error is far below that of GPS, and
 * everything after it is plain geometry.
 */
class Plane(private val origin: Place) {
    private val perLongitude = PER_LATITUDE * cos(Math.toRadians(origin.latitude))

    fun of(place: Place) = Metres((place.longitude - origin.longitude) * perLongitude, (place.latitude - origin.latitude) * PER_LATITUDE)

    private companion object {
        const val PER_LATITUDE = 6_371_000 * PI / 180
    }
}

fun distance(from: Place, to: Place) = Plane(from).of(to).length

/** The square around a place, [reach] metres in each direction. */
data class Area(val centre: Place, val reach: Double) {
    val south get() = centre.latitude - reach / 111_195
    val north get() = centre.latitude + reach / 111_195
    val west get() = centre.longitude - reach / (111_195 * cos(Math.toRadians(centre.latitude)))
    val east get() = centre.longitude + reach / (111_195 * cos(Math.toRadians(centre.latitude)))
}

/** The nearest point of the segment from [a] to [b], as a fraction of its length. */
internal fun nearest(point: Metres, a: Metres, b: Metres): Double {
    val along = b - a
    val squared = along.dot(along)
    return if (squared == 0.0) 0.0 else ((point - a).dot(along) / squared).coerceIn(0.0, 1.0)
}

/** Turns so that the direction [heading], in degrees clockwise from north, points to positive y. */
internal fun Metres.rotated(heading: Double): Metres {
    val angle = Math.toRadians(heading)
    return Metres(x * cos(angle) - y * sin(angle), x * sin(angle) + y * cos(angle))
}

/** The compass direction, in degrees clockwise from north. */
internal val Metres.heading get() = (Math.toDegrees(kotlin.math.atan2(x, y)) + 360) % 360
