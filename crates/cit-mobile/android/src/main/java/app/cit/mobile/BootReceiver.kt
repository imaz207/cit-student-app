package app.cit.mobile

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/**
 * Restores reminder alarms after a reboot / app update and re-computes them
 * when the clock or timezone changes. Rust decides from the saved settings
 * whether reminders are enabled.
 */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        when (intent.action) {
            Intent.ACTION_BOOT_COMPLETED,
            Intent.ACTION_MY_PACKAGE_REPLACED,
            Intent.ACTION_TIME_CHANGED,
            Intent.ACTION_TIMEZONE_CHANGED,
            -> BackgroundSyncScheduler.triggerNow(context)
        }
    }
}
