package app.cit.mobile

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import androidx.work.Worker
import androidx.work.WorkerParameters
import org.json.JSONArray
import org.json.JSONObject

/**
 * Runs the Rust background sync/reminder pass (see `src-tauri/src/android_bg.rs`)
 * and applies the returned notifications and reminder schedule.
 */
class BackgroundSyncWorker(appContext: Context, params: WorkerParameters) :
    Worker(appContext, params) {

    override fun doWork(): Result {
        val ctx = applicationContext
        Notifier.ensureChannels(ctx)
        return try {
            val online = isOnline(ctx)
            val raw = NativeBridge.runBackgroundSync(ctx, online)
            val root = JSONObject(raw)
            android.util.Log.i(
                "CitBackground",
                "enabled=${root.optBoolean("enabled", false)} " +
                    "schedule=${root.optJSONArray("schedule")?.length() ?: 0} " +
                    "notifications=${root.optJSONArray("notifications")?.length() ?: 0}",
            )
            if (!root.has("enabled")) return Result.retry()
            val enabled = root.optBoolean("enabled", false)
            val schedule = root.optJSONArray("schedule") ?: JSONArray()
            ReminderScheduler.replace(ctx, if (enabled) schedule.toString() else "[]")
            if (enabled) {
                val notifications = root.optJSONArray("notifications") ?: JSONArray()
                for (i in 0 until notifications.length()) {
                    val item = notifications.optJSONObject(i) ?: continue
                    Notifier.show(
                        ctx,
                        item.optInt("id", 1000 + i),
                        item.optString("channel", Notifier.CHANNEL_UPDATES),
                        item.optString("title"),
                        item.optString("body"),
                    )
                }
            }
            // Retry while a sync failure/persisted backoff is pending; the
            // Rust pass still enforces the exponential retry schedule before
            // making any network request.
            if (root.optBoolean("retry", false)) return Result.retry()
            Result.success()
        } catch (_: Throwable) {
            Result.retry()
        }
    }

    private fun isOnline(ctx: Context): Boolean {
        return try {
            val cm = ctx.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
            val network = cm.activeNetwork ?: return false
            val caps = cm.getNetworkCapabilities(network) ?: return false
            caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
        } catch (_: Exception) {
            true
        }
    }
}
