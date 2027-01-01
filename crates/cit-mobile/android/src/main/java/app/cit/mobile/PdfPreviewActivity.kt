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

/**
 * In-app PDF preview rendered with Android's [PdfRenderer]. Provides share,
 * open-in-another-app and close actions without leaving the app first.
 */
class PdfPreviewActivity : AppCompatActivity() {
    private var worker: Thread? = null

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
        val scroll = ScrollView(this).apply {
            setBackgroundColor(Color.parseColor("#E5E7EB"))
            layoutParams = FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT,
                FrameLayout.LayoutParams.MATCH_PARENT,
            )
        }
        val pages = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(8), dp(8), dp(8), dp(8))
        }
        scroll.addView(pages)
        val progress = ProgressBar(this).apply {
            layoutParams = FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT,
                FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.CENTER,
            )
        }
        content.addView(scroll)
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

        val renderWidth = (resources.displayMetrics.widthPixels - dp(16)).coerceIn(320, 1600)
        worker = Thread {
            var descriptor: ParcelFileDescriptor? = null
            var renderer: PdfRenderer? = null
            try {
                descriptor = ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
                renderer = PdfRenderer(descriptor)
                val count = renderer.pageCount
                for (index in 0 until count) {
                    if (isFinishing || isDestroyed) break
                    val page = renderer.openPage(index)
                    var width = renderWidth
                    var height = ((width.toFloat() / page.width) * page.height).toInt().coerceAtLeast(1)
                    val maxHeight = 6000
                    if (height > maxHeight) {
                        height = maxHeight
                        width = ((height.toFloat() / page.height) * page.width).toInt().coerceAtLeast(1)
                    }
                    val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
                    bitmap.eraseColor(Color.WHITE)
                    page.render(bitmap, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
                    page.close()
                    runOnUiThread {
                        if (isFinishing || isDestroyed) {
                            bitmap.recycle()
                            return@runOnUiThread
                        }
                        val image = ImageView(this).apply {
                            setImageBitmap(bitmap)
                            adjustViewBounds = true
                            scaleType = ImageView.ScaleType.FIT_CENTER
                            layoutParams = LinearLayout.LayoutParams(
                                LinearLayout.LayoutParams.MATCH_PARENT,
                                LinearLayout.LayoutParams.WRAP_CONTENT,
                            ).apply { bottomMargin = dp(8) }
                            setBackgroundColor(Color.WHITE)
                            elevation = dp(2).toFloat()
                        }
                        pages.addView(image)
                        progress.visibility = View.GONE
                    }
                }
                runOnUiThread {
                    if (!isFinishing && !isDestroyed) progress.visibility = View.GONE
                }
            } catch (_: Exception) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    progress.visibility = View.GONE
                    Toast.makeText(this, "تعذّر عرض ملف PDF.", Toast.LENGTH_SHORT).show()
                }
            } finally {
                runCatching { renderer?.close() }
                runCatching { descriptor?.close() }
            }
        }.also { it.start() }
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
        worker?.interrupt()
        super.onDestroy()
    }

    companion object {
        const val EXTRA_PATH = "path"
    }
}
