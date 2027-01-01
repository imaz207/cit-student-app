package app.cit.mobile

import android.content.Context

/**
 * Native hooks implemented in Rust (`src-tauri/src/android_bg.rs`).
 *
 * Lifecycle calls are triggered from [CitMobilePlugin]; the cold background
 * sync entry point is called from [BackgroundSyncWorker] (and implemented in
 * Rust so all portal/announcement logic stays in `cit-core`).
 */
internal object NativeBridge {
    init {
        // The Rust library is normally loaded by Tauri's MainActivity. A
        // WorkManager/BootReceiver process can start before any activity, so
        // make sure the library is loaded before calling native methods.
        try {
            System.loadLibrary("cit_student_app_lib")
        } catch (_: UnsatisfiedLinkError) {
            // Already loaded or unavailable; the JNI call will surface it.
        }
    }

    @JvmStatic
    external fun onBackground()

    @JvmStatic
    external fun onForeground()

    @JvmStatic
    external fun onBackPressed()

    /**
     * Opens the SQLite database, runs the optional background portal sync and
     * reminder checks, and returns a JSON document:
     * `{ "enabled": Boolean, "notifications": [...], "schedule": [...], "retry": Boolean }`.
     * `retry` is true when a sync failed or a persisted backoff retry is pending.
     *
     * `context` lets Rust use the application context even in a cold process
     * (WorkManager after reboot) where Tauri's ndk_context is not initialised.
     */
    @JvmStatic
    external fun runBackgroundSync(context: Context, online: Boolean): String
}
