package app.cit.mobile

import android.content.res.ColorStateList
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.pdf.PdfRenderer
import android.os.Bundle
import android.os.ParcelFileDescriptor
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import android.widget.Button
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import java.io.File
import java.util.concurrent.Executors

/**
 * In-app PDF preview rendered with Android's [PdfRenderer]. Pages are rendered
 * lazily around the visible scroll viewport and old page bitmaps are recycled,
 * so large documents do not keep every page in memory at once.
 */
class PdfPreviewActivity : AppCompatActivity() {
    private val io = Executors.newSingleThreadExecutor()
    @Volatile private var closed = false

    private lateinit var scrollView: ScrollView
    private lateinit var pages: LinearLayout
    private lateinit var progress: ProgressBar

    private var pdfDescriptor: ParcelFileDescriptor? = null
    private var pdfRenderer: PdfRenderer? = null

    private var pageWidths: IntArray = IntArray(0)
    private var pageHeights: IntArray = IntArray(0)
    private val pageViews = mutableListOf<ImageView>()
    private val pageBitmaps = mutableListOf<Bitmap?>()
    private val pageLoaded = mutableListOf<Boolean>()
    private val pagePending = mutableListOf<Boolean>()

    @Volatile private var wantedStart = 0
    @Volatile private var wantedEnd = -1
    private var firstPageShown = false
    private var errorShown = false
    private var renderWidth = 0
    private var pageGap = 0

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val path = intent.getStringExtra(EXTRA_PATH)
        val file = if (path != null) File(path) else null
        if (file == null || !file.exists()) {
            finish()
            return
        }

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.parseColor("#1F2328"))
            layoutDirection = View.LAYOUT_DIRECTION_RTL
        }

        val bar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(Color.parseColor("#1F2328"))
            setPadding(dp(8), dp(6), dp(8), dp(6))
        }
        val titleWrap = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_VERTICAL
            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
            setPadding(dp(4), 0, dp(4), 0)
        }
        val title = TextView(this).apply {
            text = "معاينة PDF"
            setTextColor(Color.WHITE)
            textSize = 14f
            setTypeface(typeface, android.graphics.Typeface.BOLD)
            maxLines = 1
            includeFontPadding = false
        }
        val subtitle = TextView(this).apply {
            text = file.name
            setTextColor(Color.parseColor("#C9D0D8"))
            textSize = 11f
            maxLines = 1
            ellipsize = android.text.TextUtils.TruncateAt.END
            textDirection = View.TEXT_DIRECTION_RTL
            includeFontPadding = false
            setPadding(0, dp(2), 0, 0)
        }
        titleWrap.addView(title)
        titleWrap.addView(subtitle)
        val shareButton = toolButton("مشاركة") {
            runCatching { ExportedFiles.share(this, file) }
                .onFailure { Toast.makeText(this, it.message ?: "تعذّرت المشاركة", Toast.LENGTH_SHORT).show() }
        }
        val openButton = toolButton("فتح") {
            runCatching {
                val uri = ExportedFiles.uriFor(this, file)
                val other = android.content.Intent(android.content.Intent.ACTION_VIEW)
                    .setDataAndType(uri, ExportedFiles.mimeFor(file))
                    .addFlags(android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION)
                startActivity(android.content.Intent.createChooser(other, "فتح باستخدام"))
            }.onFailure {
                Toast.makeText(this, it.message ?: "تعذّر الفتح", Toast.LENGTH_SHORT).show()
            }
        }
        val closeButton = toolButton("إغلاق") { finish() }
        bar.addView(titleWrap)
        bar.addView(shareButton)
        bar.addView(openButton)
        bar.addView(closeButton)
        root.addView(bar)

        val content = FrameLayout(this).apply {
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                0,
                1f,
            )
        }
        scrollView = ScrollView(this).apply {
            setBackgroundColor(Color.parseColor("#E5E7EB"))
            layoutParams = FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT,
                FrameLayout.LayoutParams.MATCH_PARENT,
            )
        }
        pages = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(8), dp(8), dp(8), dp(8))
        }
        scrollView.addView(pages)
        progress = ProgressBar(this).apply {
            layoutParams = FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT,
                FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.CENTER,
            )
        }
        content.addView(scrollView)
        content.addView(progress)
        root.addView(content)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        ViewCompat.setOnApplyWindowInsetsListener(root) { view, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars())
            view.setPadding(0, bars.top, 0, bars.bottom)
            insets
        }
        setContentView(root)
        WindowInsetsControllerCompat(window, root).isAppearanceLightStatusBars = false
        ViewCompat.requestApplyInsets(root)

        renderWidth = (resources.displayMetrics.widthPixels - dp(16)).coerceIn(320, 1600)
        pageGap = dp(8)
        scrollView.setOnScrollChangeListener { _, _, _, _, _ -> updateVisiblePages() }
        loadMetadata(file)
    }

    /** Reads page dimensions only; bitmaps are rendered on demand later. */
    private fun loadMetadata(file: File) {
        io.execute {
            try {
                val descriptor = ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
                pdfDescriptor = descriptor
                val renderer = PdfRenderer(descriptor)
                pdfRenderer = renderer
                if (closed) {
                    closeRenderer()
                    return@execute
                }
                val count = renderer.pageCount
                if (count <= 0) {
                    closeRenderer()
                    runOnUiThread { if (!closed) showError() }
                    return@execute
                }
                val widths = IntArray(count)
                val heights = IntArray(count)
                for (index in 0 until count) {
                    if (closed) {
                        closeRenderer()
                        return@execute
                    }
                    val page = renderer.openPage(index)
                    try {
                        if (page.width <= 0 || page.height <= 0) {
                            widths[index] = renderWidth
                            heights[index] = renderWidth
                            continue
                        }
                        val ratio = page.height.toFloat() / page.width.toFloat()
                        var width = renderWidth
                        var height = (width * ratio).toInt().coerceAtLeast(1)
                        if (height > MAX_PAGE_HEIGHT_PX) {
                            height = MAX_PAGE_HEIGHT_PX
                            width = (height / ratio).toInt().coerceAtLeast(1)
                        }
                        widths[index] = width
                        heights[index] = height
                    } finally {
                        runCatching { page.close() }
                    }
                }
                runOnUiThread {
                    if (!closed) setupPages(widths, heights)
                }
            } catch (_: Exception) {
                closeRenderer()
                runOnUiThread { if (!closed) showError() }
            }
        }
    }

    private fun setupPages(widths: IntArray, heights: IntArray) {
        pageWidths = widths
        pageHeights = heights
        pageViews.clear()
        pageBitmaps.clear()
        pageLoaded.clear()
        pagePending.clear()
        pages.removeAllViews()
        for (index in 0 until heights.size) {
            val image = ImageView(this).apply {
                adjustViewBounds = true
                scaleType = ImageView.ScaleType.FIT_CENTER
                setBackgroundColor(Color.WHITE)
                elevation = dp(2).toFloat()
                contentDescription = "صفحة ${index + 1}"
                layoutParams = LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    heights[index],
                ).apply { bottomMargin = pageGap }
            }
            pages.addView(image)
            pageViews.add(image)
            pageBitmaps.add(null)
            pageLoaded.add(false)
            pagePending.add(false)
        }
        scrollView.post { updateVisiblePages() }
    }

    private fun updateVisiblePages() {
        if (pageViews.isEmpty()) return
        val viewportTop = scrollView.scrollY - scrollView.height / 3
        val viewportBottom = scrollView.scrollY + scrollView.height + scrollView.height / 3
        val keepTop = scrollView.scrollY - scrollView.height * 2
        val keepBottom = scrollView.scrollY + scrollView.height * 3

        var y = pages.paddingTop
        var firstVisible = -1
        var lastVisible = -1
        for (index in pageViews.indices) {
            val height = pageHeights[index]
            val top = y
            val bottom = top + height
            y = bottom + pageGap
            if (bottom >= viewportTop && top <= viewportBottom) {
                if (firstVisible < 0) firstVisible = index
                lastVisible = index
            }
        }
        wantedStart = if (firstVisible < 0) 0 else firstVisible
        wantedEnd = if (lastVisible < 0) -1 else lastVisible

        y = pages.paddingTop
        for (index in pageViews.indices) {
            val height = pageHeights[index]
            val top = y
            val bottom = top + height
            y = bottom + pageGap
            val visible = index in wantedStart..wantedEnd
            if (visible && !pageLoaded[index] && !pagePending[index]) requestPage(index)
            if (!visible && (bottom < keepTop || top > keepBottom)) {
                recyclePage(index)
            }
        }
    }

    private fun requestPage(index: Int) {
        if (index !in pageViews.indices || pagePending[index] || pageLoaded[index]) return
        pagePending[index] = true
        io.execute {
            if (closed) return@execute
            if (!isWanted(index)) {
                runOnUiThread { clearPending(index) }
                return@execute
            }
            val renderer = pdfRenderer
            if (renderer == null) {
                runOnUiThread { clearPending(index) }
                return@execute
            }
            var bitmap: Bitmap? = null
            try {
                val page = renderer.openPage(index)
                try {
                    bitmap = Bitmap.createBitmap(
                        pageWidths[index],
                        pageHeights[index],
                        Bitmap.Config.ARGB_8888,
                    )
                    bitmap.eraseColor(Color.WHITE)
                    page.render(bitmap, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
                } finally {
                    runCatching { page.close() }
                }
                val rendered = bitmap ?: return@execute
                if (closed || !isWanted(index)) {
                    rendered.recycle()
                    runOnUiThread { clearPending(index) }
                    return@execute
                }
                runOnUiThread {
                    if (closed || index !in pageViews.indices) {
                        rendered.recycle()
                        return@runOnUiThread
                    }
                    if (!isWanted(index) || pageLoaded[index]) {
                        rendered.recycle()
                        pagePending[index] = false
                        return@runOnUiThread
                    }
                    pageViews[index].setImageBitmap(rendered)
                    pageBitmaps[index] = rendered
                    pageLoaded[index] = true
                    pagePending[index] = false
                    if (!firstPageShown) {
                        firstPageShown = true
                        progress.visibility = View.GONE
                    }
                }
            } catch (_: Exception) {
                bitmap?.let { if (!it.isRecycled) it.recycle() }
                runOnUiThread {
                    clearPending(index)
                    if (!errorShown) {
                        errorShown = true
                        progress.visibility = View.GONE
                        Toast.makeText(this, "تعذّر عرض بعض صفحات PDF.", Toast.LENGTH_SHORT).show()
                    }
                }
            }
        }
    }

    private fun isWanted(index: Int): Boolean = index in wantedStart..wantedEnd

    private fun clearPending(index: Int) {
        if (index !in pagePending.indices) return
        pagePending[index] = false
        if (!closed && isWanted(index) && !pageLoaded[index]) updateVisiblePages()
    }

    private fun recyclePage(index: Int) {
        if (index !in pageLoaded.indices || !pageLoaded[index]) return
        pageLoaded[index] = false
        pagePending[index] = false
        pageViews[index].setImageDrawable(null)
        pageBitmaps[index]?.let { if (!it.isRecycled) it.recycle() }
        pageBitmaps[index] = null
    }

    private fun closeRenderer() {
        runCatching { pdfRenderer?.close() }
        pdfRenderer = null
        runCatching { pdfDescriptor?.close() }
        pdfDescriptor = null
    }

    private fun showError() {
        progress.visibility = View.GONE
        if (!errorShown) {
            errorShown = true
            Toast.makeText(this, "تعذّر عرض ملف PDF.", Toast.LENGTH_SHORT).show()
        }
    }

    private fun toolButton(label: String, onClick: () -> Unit): Button =
        Button(this).apply {
            text = label
            textSize = 13f
            isAllCaps = false
            isSingleLine = true
            includeFontPadding = false
            setTextColor(Color.WHITE)
            minimumWidth = 0
            minWidth = 0
            minimumHeight = 0
            minHeight = 0
            stateListAnimator = null
            backgroundTintList = ColorStateList.valueOf(Color.parseColor("#3A414C"))
            setPadding(dp(10), dp(6), dp(10), dp(6))
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { marginStart = dp(4) }
            setOnClickListener { onClick() }
        }

    private fun dp(value: Int): Int =
        (value * resources.displayMetrics.density).toInt()

    override fun onPause() {
        // Protect the recents preview of the rendered PDF while backgrounded.
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        super.onPause()
    }

    override fun onResume() {
        super.onResume()
        window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
    }

    override fun onDestroy() {
        closed = true
        runCatching { io.execute { closeRenderer() } }
        runCatching { io.shutdown() }
        super.onDestroy()
    }

    companion object {
        const val EXTRA_PATH = "path"
        private const val MAX_PAGE_HEIGHT_PX = 6000
    }
}
