package app.cit.mobile

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat

/**
 * Local notifications for reminders and background updates.
 *
 * All notification texts are generic and never contain grades, names, IDs or
 * course details, so they are safe on the lock screen.
 */
object Notifier {
    const val CHANNEL_REMINDERS = "cit_reminders"
    const val CHANNEL_UPDATES = "cit_updates"

    @JvmStatic
    fun ensureChannels(context: Context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (manager.getNotificationChannel(CHANNEL_REMINDERS) == null) {
            val reminders = NotificationChannel(
                CHANNEL_REMINDERS,
                "تذكيرات المحاضرات والامتحانات",
                NotificationManager.IMPORTANCE_HIGH,
            ).apply {
                description = "تذكير قبل بدء المحاضرة ومواعيد الامتحانات."
                enableVibration(true)
            }
            manager.createNotificationChannel(reminders)
        }
        if (manager.getNotificationChannel(CHANNEL_UPDATES) == null) {
            val updates = NotificationChannel(
                CHANNEL_UPDATES,
                "إعلانات وتحديثات الكلية",
                NotificationManager.IMPORTANCE_DEFAULT,
            ).apply {
                description = "إعلانات جديدة وتحديثات في النتائج والجداول."
            }
            manager.createNotificationChannel(updates)
        }
    }

    private fun launchIntent(context: Context): PendingIntent? {
        val intent = context.packageManager.getLaunchIntentForPackage(context.packageName) ?: return null
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP)
        return PendingIntent.getActivity(
            context,
            0,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
    }

    @JvmStatic
    fun show(context: Context, id: Int, channel: String, title: String, body: String) {
        ensureChannels(context)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) !=
            PackageManager.PERMISSION_GRANTED
        ) {
            return
        }
        val builder = NotificationCompat.Builder(context, channel)
            .setSmallIcon(R.drawable.ic_stat_notify)
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(NotificationCompat.BigTextStyle().bigText(body))
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setCategory(NotificationCompat.CATEGORY_REMINDER)
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .setAutoCancel(true)
        launchIntent(context)?.let { builder.setContentIntent(it) }
        try {
            NotificationManagerCompat.from(context).notify(id, builder.build())
        } catch (_: SecurityException) {
            // Permission revoked between the check and notify().
        }
    }
}
