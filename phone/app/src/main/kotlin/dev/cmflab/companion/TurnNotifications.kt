package dev.cmflab.companion

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import dev.cmflab.core.Guidance
import dev.cmflab.core.TurnAlerts
import java.util.Locale

/**
 * Turns of Google Maps as ordinary notifications, which the manufacturer's app passes on to a watch without community
 * firmware. Maps' own one is not enough: it is permanent, and changes every few seconds.
 */
class TurnNotifications(private val context: Context, private val store: Store) {
    private val alerts = TurnAlerts()

    /** To be called with everything Maps says, and with null when it stops. */
    fun show(guidance: Guidance?) {
        val wanted = guidance?.takeIf { store.turnAlerts }
        val isNew = alerts.next(wanted)
        if (wanted == null) manager(context).cancel(NOTIFICATION) else if (isNew) post(context, wanted.metres, wanted.instruction)
    }

    companion object {
        private const val CHANNEL = "turns"
        internal const val NOTIFICATION = 2

        /** An example, so that the user can see whether it reaches the watch without going anywhere. */
        fun tryOut(context: Context) = post(context, 40, context.getString(R.string.turns_example))

        private fun manager(context: Context) = context.getSystemService(NotificationManager::class.java)

        private fun post(context: Context, metres: Int?, instruction: String) {
            val manager = manager(context)
            // Silent on the phone, where Maps speaks, but not of low importance: such ones may not be passed on to watches.
            val channel = NotificationChannel(CHANNEL, context.getString(R.string.turns_channel), NotificationManager.IMPORTANCE_DEFAULT)
            channel.setSound(null, null)
            channel.enableVibration(false)
            manager.createNotificationChannel(channel)
            manager.cancel(NOTIFICATION) // a new one, and not a change of the last, which a watch may not show
            // Without the category for navigation: this is a message about a moment, and must not be read as a trip again.
            manager.notify(
                NOTIFICATION,
                Notification.Builder(context, CHANNEL)
                    .setSmallIcon(R.drawable.ic_watch)
                    .setContentTitle(metres?.let(::distance) ?: context.getString(R.string.turns_channel))
                    .setContentText(instruction)
                    .setAutoCancel(true)
                    .build(),
            )
        }

        private fun distance(metres: Int) = if (metres < 1000) "$metres m" else String.format(Locale.getDefault(), "%.1f km", metres / 1000.0)
    }
}
