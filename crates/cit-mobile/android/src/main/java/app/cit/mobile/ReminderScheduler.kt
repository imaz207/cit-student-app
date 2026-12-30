package app.cit.mobile

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import org.json.JSONArray

/**
 * Replaces the set of scheduled local reminder alarms.
 *
 * Rust computes the upcoming lecture/exam reminders from the cached timetable
 * and exams and passes them as a JSON array of
 * `{id, at, channel, title, body}` objects. Only the reminder ids are kept
 * locally so old alarms can be cancelled cleanly on the next replacement.
 */
object ReminderScheduler {
    private const val PREFS = "cit_scheduled_reminders"
    private const val KEY_IDS = "ids"
    const val ACTION = "app.cit.mobile.REMINDER"

    @JvmStatic
    fun replace(context: Context, json: String) {
        val ctx = context.applicationContext
        val manager = ctx.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val prefs = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

        val previous = prefs.getStringSet(KEY_IDS, emptySet()) ?: emptySet()
        for (raw in previous) {
            raw.toIntOrNull()?.let { cancel(ctx, manager, it) }
        }

        val scheduled = mutableSetOf<String>()
        val now = System.currentTimeMillis()
        val items = try {
            JSONArray(json)
        } catch (_: Exception) {
            JSONArray()
        }
        for (index in 0 until items.length()) {
            val item = items.optJSONObject(index) ?: continue
            val id = item.optInt("id", 0)
            val at = item.optLong("at", 0L)
            if (id <= 0 || at <= now) continue
            val intent = Intent(ctx, ReminderReceiver::class.java).setAction(ACTION)
                .putExtra("id", id)
                .putExtra("channel", item.optString("channel", Notifier.CHANNEL_REMINDERS))
                .putExtra("title", item.optString("title"))
                .putExtra("body", item.optString("body"))
            val pending = PendingIntent.getBroadcast(
                ctx,
                id,
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            val canExact = Build.VERSION.SDK_INT < Build.VERSION_CODES.S || manager.canScheduleExactAlarms()
            try {
                if (canExact) {
                    manager.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pending)
                } else {
                    manager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pending)
                }
                scheduled.add(id.toString())
            } catch (_: SecurityException) {
                // Exact-alarm access revoked after the check: fall back to inexact.
                try {
                    manager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pending)
                    scheduled.add(id.toString())
                } catch (_: Exception) {
                }
            }
        }
        prefs.edit().putStringSet(KEY_IDS, scheduled).apply()
    }

    private fun cancel(context: Context, manager: AlarmManager, id: Int) {
        val intent = Intent(context, ReminderReceiver::class.java).setAction(ACTION)
        val pending = PendingIntent.getBroadcast(
            context,
            id,
            intent,
            PendingIntent.FLAG_NO_CREATE or PendingIntent.FLAG_IMMUTABLE,
        )
        if (pending != null) {
            manager.cancel(pending)
            pending.cancel()
        }
    }
}
