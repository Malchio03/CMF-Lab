package dev.cmflab.companion

import android.Manifest.permission.ACCESS_BACKGROUND_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.content.Context
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.location.LocationRequest
import android.os.Handler
import dev.cmflab.core.Fix
import dev.cmflab.core.Place

/** Where the phone is, only while somebody needs it. Uses Android itself and not Google's services. */
class Locations(private val context: Context, private val handler: Handler, private val onFix: (Fix) -> Unit) {
    private val manager = checkNotNull(context.getSystemService(LocationManager::class.java))
    private val listener = LocationListener { onFix(fix(it)) }
    private var running = false

    fun follow(wanted: Boolean) {
        if (wanted == running) return
        if (!wanted) {
            manager.removeUpdates(listener)
            running = false
            return
        }
        // fused: also uses the motion sensors, where the phone can do that
        val provider = listOf(LocationManager.FUSED_PROVIDER, LocationManager.GPS_PROVIDER).firstOrNull(manager::hasProvider) ?: return
        if (context.checkSelfPermission(ACCESS_FINE_LOCATION) != PERMISSION_GRANTED) return
        val request = LocationRequest.Builder(EVERY_MS).setQuality(LocationRequest.QUALITY_HIGH_ACCURACY).build()
        manager.requestLocationUpdates(provider, request, { handler.post(it) }, listener)
        running = true
    }

    private fun fix(location: Location) = Fix(
        Place(location.latitude, location.longitude),
        location.accuracy.toDouble(),
        // somebody who stands still has no direction, whatever the receiver says
        location.bearing.toDouble().takeIf { location.hasBearing() && location.speed >= WALKING },
    )

    companion object {
        private const val EVERY_MS = 1000L
        private const val WALKING = 0.7f

        fun isAllowed(context: Context) = context.checkSelfPermission(ACCESS_FINE_LOCATION) == PERMISSION_GRANTED

        /** Also when the companion was not opened: for a trip that begins in another app. */
        fun isAlwaysAllowed(context: Context) =
            isAllowed(context) && context.checkSelfPermission(ACCESS_BACKGROUND_LOCATION) == PERMISSION_GRANTED

        fun isOn(context: Context) = context.getSystemService(LocationManager::class.java)?.isLocationEnabled == true
    }
}
