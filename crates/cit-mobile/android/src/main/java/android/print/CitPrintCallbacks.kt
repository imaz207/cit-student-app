package android.print

/**
 * `PrintDocumentAdapter.LayoutResultCallback` and `WriteResultCallback` have
 * package-private constructors, so app code cannot subclass them directly.
 * These tiny helpers live in the same package so [app.cit.mobile.WebViewPdfPrinter]
 * can drive the WebView print adapter straight into a PDF file without showing
 * the system print dialog.
 */
class CitLayoutResultCallback(
    private val onFinished: (PrintDocumentInfo?, Boolean) -> Unit,
    private val onFailed: (CharSequence?) -> Unit,
) : PrintDocumentAdapter.LayoutResultCallback() {
    override fun onLayoutFinished(info: PrintDocumentInfo?, changed: Boolean) {
        onFinished(info, changed)
    }

    override fun onLayoutFailed(error: CharSequence?) {
        onFailed(error)
    }
}

class CitWriteResultCallback(
    private val onFinished: () -> Unit,
    private val onFailed: (CharSequence?) -> Unit,
) : PrintDocumentAdapter.WriteResultCallback() {
    override fun onWriteFinished(pages: Array<out PageRange>?) {
        onFinished()
    }

    override fun onWriteFailed(error: CharSequence?) {
        onFailed(error)
    }
}
