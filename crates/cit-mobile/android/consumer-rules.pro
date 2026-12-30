# Classes called from Rust via JNI, instantiated by Tauri by name, or declared
# in the manifest must keep their names and members in release builds.
-keep class app.cit.mobile.** { *; }
-keep class android.print.CitLayoutResultCallback { *; }
-keep class android.print.CitWriteResultCallback { *; }
