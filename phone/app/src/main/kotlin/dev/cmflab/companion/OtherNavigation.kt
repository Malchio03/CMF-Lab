package dev.cmflab.companion

import android.app.Notification
import android.app.PendingIntent
import android.service.notification.StatusBarNotification
import android.util.Log
import dev.cmflab.core.AckResult
import dev.cmflab.core.GoogleMaps
import dev.cmflab.core.Guidance

/**
 * Follows the notification that Google Maps shows while it navigates. Its texts say where the user is, so they are never
 * logged. [show] gets what it says, or null when it is gone, and what presses its button to end the trip, if it has one.
 */
class OtherNavigation(private val show: (Guidance?, (() -> AckResult)?) -> Unit) {
    /** The notification that is followed. */
    private var key: String? = null

    /** Everything that is on the phone now, after the access began; nothing after it ended. */
    fun present(notifications: List<StatusBarNotification>) {
        val current = notifications.lastOrNull(::isNavigation)
        if (current == null) stopped() else posted(current)
    }

    fun posted(posted: StatusBarNotification) {
        if (!isNavigation(posted)) {
            removed(posted) // the same one, but no longer about a trip
            return
        }
        val notification = posted.notification
        val extras = notification.extras
        fun text(name: String) = extras.getCharSequence(name)?.toString()
        val guidance = GoogleMaps.read(
            text(Notification.EXTRA_TITLE), text(Notification.EXTRA_TEXT), text(Notification.EXTRA_SUB_TEXT),
            extras.getInt(Notification.EXTRA_PROGRESS), extras.getInt(Notification.EXTRA_PROGRESS_MAX),
        )
        key = posted.key
        val button = notification.actions.orEmpty().firstOrNull { it.actionIntent != null && END.containsMatchIn(it.title ?: "") }
        show(guidance, button?.let { { press(it.actionIntent) } })
    }

    fun removed(notification: StatusBarNotification) {
        if (notification.key == key) stopped()
    }

    private fun stopped() {
        key = null
        show(null, null)
    }

    private fun isNavigation(posted: StatusBarNotification) =
        posted.packageName in navigators && posted.notification.category == Notification.CATEGORY_NAVIGATION

    private fun press(button: PendingIntent) = try {
        button.send()
        AckResult.DONE
    } catch (canceled: PendingIntent.CanceledException) {
        Log.i("OtherNavigation", "the button to end the trip is no longer valid", canceled)
        AckResult.FAILED
    }

    private companion object {
        /** Seen: "Exit navigation" and "End trip". Another button could do anything, so only one with such a name is pressed. */
        val END = Regex("""^(exit|end|stop|esci|termina|fine|interrompi)\b""", RegexOption.IGNORE_CASE)
    }
}
