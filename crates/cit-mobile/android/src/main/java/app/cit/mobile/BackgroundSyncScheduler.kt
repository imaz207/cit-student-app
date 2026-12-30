package app.cit.mobile

import android.content.Context
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import java.util.concurrent.TimeUnit

/**
 * Schedules the background sync worker. Disabled by default and only enabled
 * while the user opted into reminders; the periodic interval is relaxed
 * (every 2–3 hours) to keep battery impact low.
 */
object BackgroundSyncScheduler {
    private const val PERIODIC_WORK = "cit-background-sync"
    private const val NOW_WORK = "cit-background-sync-now"

    @JvmStatic
    fun setEnabled(context: Context, enabled: Boolean) {
        val ctx = context.applicationContext
        val manager = WorkManager.getInstance(ctx)
        if (!enabled) {
            manager.cancelUniqueWork(PERIODIC_WORK)
            manager.cancelUniqueWork(NOW_WORK)
            ReminderScheduler.replace(ctx, "[]")
            return
        }
        val constraints = Constraints.Builder()
            .setRequiredNetworkType(NetworkType.CONNECTED)
            .build()
        val periodic = PeriodicWorkRequestBuilder<BackgroundSyncWorker>(
            2,
            TimeUnit.HOURS,
            30,
            TimeUnit.MINUTES,
        )
            .setConstraints(constraints)
            .build()
        manager.enqueueUniquePeriodicWork(
            PERIODIC_WORK,
            ExistingPeriodicWorkPolicy.UPDATE,
            periodic,
        )
    }

    /**
     * Runs one pass as soon as possible (used when reminders are enabled and
     * after boot/time changes). No network constraint: the Rust pass skips
     * network work while offline but still restores local reminder alarms.
     */
    @JvmStatic
    fun triggerNow(context: Context) {
        val request = OneTimeWorkRequestBuilder<BackgroundSyncWorker>().build()
        WorkManager.getInstance(context.applicationContext).enqueueUniqueWork(
            NOW_WORK,
            ExistingWorkPolicy.REPLACE,
            request,
        )
    }
}
