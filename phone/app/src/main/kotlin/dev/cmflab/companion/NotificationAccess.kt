package dev.cmflab.companion

import android.app.NotificationManager
import android.content.ComponentName
import android.content.Context
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import android.util.Log

/**
 * Android binds this service while the user grants the companion access to notifications. The same permission opens the
 * media sessions of other apps. All calls come on the main thread.
 */
class NotificationAccess : NotificationListenerService() {
    interface Observer {
        /** [access] is null when the permission is gone. */
        fun onAccess(access: NotificationAccess?)
        fun onPosted(notification: StatusBarNotification)
        fun onRemoved(notification: StatusBarNotification)
    }

    /** Here and not in [WatchService], which only runs for a watch with CMF Lab on it. */
    private val turns by lazy { TurnNotifications(this, Store(this)).let { OtherNavigation { guidance, _ -> it.show(guidance) } } }

    override fun onListenerConnected() {
        connected = this
        turns.present(present())
        observer?.onAccess(this)
    }

    override fun onListenerDisconnected() = lost()

    override fun onNotificationPosted(notification: StatusBarNotification) {
        turns.posted(notification)
        observer?.onPosted(notification)
    }

    override fun onNotificationRemoved(notification: StatusBarNotification) {
        turns.removed(notification)
        observer?.onRemoved(notification)
    }

    /** What is on the screen now; nothing if the permission went away a moment ago. */
    fun present(): List<StatusBarNotification> = try {
        activeNotifications.orEmpty().toList()
    } catch (refused: SecurityException) {
        Log.i("NotificationAccess", "access was revoked in the meantime", refused)
        emptyList()
    }

    /** What the app that posted it calls the conversation, if it told Android. */
    fun conversationName(key: String): String? {
        val ranking = Ranking()
        if (currentRanking?.getRanking(key, ranking) != true) return null
        return ranking.conversationShortcutInfo?.run { longLabel ?: shortLabel }?.toString()?.takeIf(String::isNotBlank)
    }

    override fun onDestroy() {
        lost()
        super.onDestroy()
    }

    private fun lost() {
        if (connected != this) return
        connected = null
        observer?.onAccess(null)
    }

    companion object {
        private var connected: NotificationAccess? = null
        private var observer: Observer? = null

        /** Tells the observer the present state at once. There is one observer, [WatchService]. */
        fun observe(observer: Observer) {
            this.observer = observer
            observer.onAccess(connected)
        }

        fun ignore(observer: Observer) {
            if (this.observer == observer) this.observer = null
        }

        fun component(context: Context) = ComponentName(context, NotificationAccess::class.java)

        fun isGranted(context: Context) =
            context.getSystemService(NotificationManager::class.java).isNotificationListenerAccessGranted(component(context))
    }
}
