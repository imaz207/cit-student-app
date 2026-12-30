package app.cit.mobile

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/** Posts the notification for a scheduled lecture/exam reminder alarm. */
class ReminderReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val id = intent.getIntExtra("id", 0)
        if (id <= 0) return
        val title = intent.getStringExtra("title") ?: return
        val body = intent.getStringExtra("body") ?: ""
        val channel = intent.getStringExtra("channel") ?: Notifier.CHANNEL_REMINDERS
        Notifier.show(context, id, channel, title, body)
    }
}
