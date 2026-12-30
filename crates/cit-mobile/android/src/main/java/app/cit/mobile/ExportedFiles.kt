package app.cit.mobile

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.core.content.FileProvider
import java.io.File

/** Opens/shares files inside the app's private exports folder. */
object ExportedFiles {
    // Uses the FileProvider declared by the Tauri Android app template; the
    // build script adds the private `cit-exports/` folder to its paths.
    fun authority(context: Context): String = context.packageName + ".fileprovider"

    fun uriFor(context: Context, file: File): Uri =
        FileProvider.getUriForFile(context, authority(context), file)

    fun mimeFor(file: File): String = when (file.extension.lowercase()) {
        "pdf" -> "application/pdf"
        "ics" -> "text/calendar"
        else -> "application/octet-stream"
    }

    /** PDFs open in the built-in preview; other files open in a system app. */
    fun open(context: Context, file: File) {
        if (file.extension.equals("pdf", ignoreCase = true)) {
            val intent = Intent(context, PdfPreviewActivity::class.java)
                .putExtra(PdfPreviewActivity.EXTRA_PATH, file.absolutePath)
            if (context !is Activity) intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            context.startActivity(intent)
            return
        }
        val uri = uriFor(context, file)
        val intent = Intent(Intent.ACTION_VIEW)
            .setDataAndType(uri, mimeFor(file))
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        if (context !is Activity) intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        try {
            context.startActivity(Intent.createChooser(intent, "فتح الملف"))
        } catch (_: ActivityNotFoundException) {
            throw IllegalStateException("لا يوجد تطبيق مناسب لفتح هذا الملف.")
        }
    }

    fun share(context: Context, file: File) {
        val uri = uriFor(context, file)
        val intent = Intent(Intent.ACTION_SEND)
            .setType(mimeFor(file))
            .putExtra(Intent.EXTRA_STREAM, uri)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        if (context !is Activity) intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        try {
            context.startActivity(Intent.createChooser(intent, "مشاركة الملف"))
        } catch (_: ActivityNotFoundException) {
            throw IllegalStateException("لا يوجد تطبيق مناسب للمشاركة.")
        }
    }
}
