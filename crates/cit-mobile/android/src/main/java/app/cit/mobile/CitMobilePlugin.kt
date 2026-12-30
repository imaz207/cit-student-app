package app.cit.mobile

import android.Manifest
import android.app.Activity
import android.app.AlarmManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.view.WindowManager
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import app.tauri.annotation.Command
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File

/**
 * Cit Student's local Tauri plugin.
 *
 * - Lifecycle: sets FLAG_SECURE as soon as the activity pauses so the recents
 *   preview never shows app data, and asks Rust to lock the app on stop.
 *   The flag is only set while backgrounded, so in-app screenshots remain
 *   allowed.
 * - Back button: forwards to the frontend, which applies the logical back
 *   order (overlays -> screens -> exit).
 * - PDF export: drives the current WebView's print adapter into a PDF file.
 * - Permissions: notification and exact-alarm prompts are requested only when
 *   the user enables reminders.
 */
class CitMobilePlugin(private val activity: Activity) : Plugin(activity) {
    private var backCallback: OnBackPressedCallback? = null
    private var webViewRef: WebView? = null
    private var notificationLauncher: ActivityResultLauncher<String>? = null
    private var pendingNotificationInvoke: Invoke? = null

    override fun load(webView: WebView) {
        webViewRef = webView
        // Honour the viewport meta width so the print document can pin its
        // layout to the A4 content width while exporting PDFs.
        webView.settings.useWideViewPort = true
        webView.settings.loadWithOverviewMode = true
        Notifier.ensureChannels(activity)
        val host = activity as? AppCompatActivity ?: return
        val callback = object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                NativeBridge.onBackPressed()
            }
        }
        backCallback = callback
        // Register without a LifecycleOwner: plugin.load() runs after the
        // activity is already RESUMED, and LifecycleOwner registration is only
        // allowed before STARTED. The callback is removed in onDestroy.
        host.onBackPressedDispatcher.addCallback(callback)
        // Use the registry directly (without a LifecycleOwner) because load()
        // runs after the activity is RESUMED.
        notificationLauncher = host.activityResultRegistry.register(
            "cit-notification-permission",
            ActivityResultContracts.RequestPermission(),
        ) { granted ->
            val pending = pendingNotificationInvoke
            pendingNotificationInvoke = null
            val result = JSObject()
            result.put("granted", granted)
            pending?.resolve(result)
        }
    }

    override fun onPause(activity: AppCompatActivity) {
        activity.window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
    }

    override fun onStop(activity: AppCompatActivity) {
        NativeBridge.onBackground()
    }

    override fun onResume(activity: AppCompatActivity) {
        activity.window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
        NativeBridge.onForeground()
    }

    override fun onDestroy(activity: AppCompatActivity) {
        backCallback?.remove()
        backCallback = null
        runCatching { notificationLauncher?.unregister() }
        notificationLauncher = null
    }

    /**
     * Frontend asks the native side to move the task to the background when
     * the Android back button is pressed at the root screen. This mirrors the
     * platform's default back behavior and preserves app state.
     */
    @Command
    fun exitApp(invoke: Invoke) {
        activity.runOnUiThread { activity.moveTaskToBack(true) }
        invoke.resolve(JSObject())
    }

    /**
     * Renders the currently displayed PrintDoc page to `path` and copies the
     * finished PDF to the public Downloads/CIT Student folder.
     */
    @Command
    fun renderPdf(invoke: Invoke) {
        val args = invoke.getArgs()
        val path = args.optString("path")
        val landscape = args.optBoolean("landscape", false)
        val webView = webViewRef
        if (path.isEmpty() || webView == null) {
            invoke.reject("حالة الطباعة غير جاهزة.")
            return
        }
        activity.runOnUiThread {
            try {
                WebViewPdfPrinter.print(
                    webView,
                    path,
                    landscape,
                    { pages ->
                        Thread {
                            val saved = DownloadsWriter.copyToDownloads(activity.applicationContext, File(path))
                            activity.runOnUiThread {
                                val result = JSObject()
                                result.put("pageCount", pages)
                                result.put("savedTo", saved ?: "")
                                invoke.resolve(result)
                            }
                        }.start()
                    },
                    { message -> activity.runOnUiThread { invoke.reject(message) } },
                )
            } catch (e: Exception) {
                invoke.reject(e.message ?: "تعذّر إنشاء ملف PDF.")
            }
        }
    }

    @Command
    fun openExported(invoke: Invoke) {
        val path = invoke.getArgs().optString("path")
        val file = File(path)
        if (path.isEmpty() || !file.exists()) {
            invoke.reject("الملف غير موجود.")
            return
        }
        activity.runOnUiThread {
            try {
                ExportedFiles.open(activity, file)
                invoke.resolve(JSObject())
            } catch (e: Exception) {
                invoke.reject(e.message ?: "تعذّر فتح الملف.")
            }
        }
    }

    @Command
    fun shareExported(invoke: Invoke) {
        val path = invoke.getArgs().optString("path")
        val file = File(path)
        if (path.isEmpty() || !file.exists()) {
            invoke.reject("الملف غير موجود.")
            return
        }
        activity.runOnUiThread {
            try {
                ExportedFiles.share(activity, file)
                invoke.resolve(JSObject())
            } catch (e: Exception) {
                invoke.reject(e.message ?: "تعذّرت مشاركة الملف.")
            }
        }
    }

    /** Shows the system notification permission prompt on Android 13+. */
    @Command
    fun requestNotificationPermission(invoke: Invoke) {
        Notifier.ensureChannels(activity)
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
            ContextCompat.checkSelfPermission(activity, Manifest.permission.POST_NOTIFICATIONS) ==
            PackageManager.PERMISSION_GRANTED
        ) {
            val result = JSObject()
            result.put("granted", true)
            invoke.resolve(result)
            return
        }
        val launcher = notificationLauncher
        if (launcher == null) {
            val result = JSObject()
            result.put("granted", false)
            invoke.resolve(result)
            return
        }
        val previous = pendingNotificationInvoke
        pendingNotificationInvoke = invoke
        val cancelled = JSObject()
        cancelled.put("granted", false)
        previous?.resolve(cancelled)
        activity.runOnUiThread {
            try {
                launcher.launch(Manifest.permission.POST_NOTIFICATIONS)
            } catch (e: Exception) {
                pendingNotificationInvoke = null
                invoke.reject(e.message ?: "تعذّر طلب إذن الإشعارات.")
            }
        }
    }

    /**
     * Asks for exact-alarm access on Android 12/12L (the "Alarms & reminders"
     * screen). Android 13+ grants it through USE_EXACT_ALARM at install.
     */
    @Command
    fun requestExactAlarmPermission(invoke: Invoke) {
        var exact = true
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            val manager = activity.getSystemService(Context.ALARM_SERVICE) as AlarmManager
            exact = manager.canScheduleExactAlarms()
            if (!exact) {
                try {
                    activity.startActivity(
                        Intent(
                            Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM,
                            Uri.parse("package:" + activity.packageName),
                        ),
                    )
                } catch (_: Exception) {
                    // Settings screen unavailable on this ROM.
                }
            }
        }
        val result = JSObject()
        result.put("exact", exact)
        invoke.resolve(result)
    }
}
