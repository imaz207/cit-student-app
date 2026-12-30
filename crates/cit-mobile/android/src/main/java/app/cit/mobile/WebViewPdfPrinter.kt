package app.cit.mobile

import android.os.ParcelFileDescriptor
import android.print.CitLayoutResultCallback
import android.print.CitWriteResultCallback
import android.print.PageRange
import android.print.PrintAttributes
import android.print.PrintDocumentAdapter
import android.webkit.WebView
import java.io.File

/**
 * Drives the current WebView's [PrintDocumentAdapter] straight into a PDF file
 * (no system print dialog). The page rendered is the in-app `PrintDoc` overlay.
 */
object WebViewPdfPrinter {
    fun print(
        webView: WebView,
        path: String,
        landscape: Boolean,
        onDone: (Int) -> Unit,
        onError: (String) -> Unit,
    ) {
        val file = File(path)
        file.parentFile?.mkdirs()
        if (file.exists()) file.delete()
        val pfd = ParcelFileDescriptor.open(
            file,
            ParcelFileDescriptor.MODE_CREATE or
                ParcelFileDescriptor.MODE_READ_WRITE or
                ParcelFileDescriptor.MODE_TRUNCATE,
        )
        val media = if (landscape) {
            PrintAttributes.MediaSize.ISO_A4.asLandscape()
        } else {
            PrintAttributes.MediaSize.ISO_A4
        }
        // Keep the resolution at 72 dpi (PDF points): Android's WebView print
        // adapter subtracts the margin values from the page size in "dots",
        // so a higher dpi here inflates the margins and shrinks the printable
        // layout width (e.g. 300 dpi made 0.38in margins 114pt wide).
        val attributes = PrintAttributes.Builder()
            .setMediaSize(media)
            .setResolution(PrintAttributes.Resolution("cit", "cit", 72, 72))
            .setMinMargins(PrintAttributes.Margins(380, 380, 380, 480))
            .build()
        webView.invalidate()
        val adapter = webView.createPrintDocumentAdapter("CIT Student")
        adapter.onStart()
        adapter.onLayout(
            null,
            attributes,
            null,
            CitLayoutResultCallback(
                { info, _ ->
                    val reportedPages = info?.pageCount ?: -1
                    android.util.Log.i(
                        "CitPrint",
                        "layout finished pages=$reportedPages type=${info?.contentType}",
                    )
                    if (info == null) {
                        runCatching { pfd.close() }
                        onError("تعذّر تجهيز صفحات المستند.")
                        return@CitLayoutResultCallback
                    }
                    val ranges = arrayOf(PageRange.ALL_PAGES)
                    adapter.onWrite(
                        ranges,
                        pfd,
                        null,
                        CitWriteResultCallback(
                            {
                                runCatching { pfd.close() }
                                val written = if (file.exists()) file.length() else 0L
                                android.util.Log.i(
                                    "CitPrint",
                                    "write finished reportedPages=$reportedPages bytes=$written",
                                )
                                if (written <= 0L) {
                                    runCatching { file.delete() }
                                    onError("لم يتم توليد أي صفحة للمستند.")
                                } else {
                                    onDone(if (reportedPages > 0) reportedPages else 1)
                                }
                            },
                            { error ->
                                runCatching { pfd.close() }
                                runCatching { file.delete() }
                                onError(error?.toString() ?: "تعذّر كتابة ملف PDF.")
                            },
                        ),
                    )
                },
                { error ->
                    android.util.Log.w("CitPrint", "layout failed: $error")
                    runCatching { pfd.close() }
                    runCatching { file.delete() }
                    onError(error?.toString() ?: "تعذّر تجهيز صفحات المستند.")
                },
            ),
            null,
        )
    }
}
