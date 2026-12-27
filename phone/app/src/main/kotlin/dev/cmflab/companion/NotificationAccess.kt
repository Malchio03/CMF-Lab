package dev.cmflab.companion

import android.app.NotificationManager
import android.content.ComponentName
import android.content.Context
import android.service.notification.NotificationListenerService

/**
 * Android binds this service while the user grants the companion access to notifications. The same permission opens the
 * media sessions of other apps. All calls come on the main thread.
 */
class NotificationAccess : NotificationListenerService() {
    fun interface Observer {
        /** [access] is null when the permission is gone. */
        fun onAccess(access: NotificationAccess?)
    }

    override fun onListenerConnected() {
        connected = this
        observer?.onAccess(this)
    }

    override fun onListenerDisconnected() = lost()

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
