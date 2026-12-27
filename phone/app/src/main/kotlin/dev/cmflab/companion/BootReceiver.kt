package dev.cmflab.companion

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/** Brings the connection back after a restart of the phone or an update of the app. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action in listOf(Intent.ACTION_BOOT_COMPLETED, Intent.ACTION_MY_PACKAGE_REPLACED)) {
            WatchService.startIfWanted(context)
        }
    }
}
