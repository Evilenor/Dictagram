package io.github.evilenor.dictagram

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import kotlin.math.ceil

/** The Windows dictation panel, drawn by the same Rust code into a bitmap. */
class PanelView(context: Context, private val voice: Voice?, private val hit: (Int) -> Unit) : View(context) {
    private var bitmap: Bitmap? = null
    private var scale = 1f
    private var offset = 0f
    private val born = SystemClock.uptimeMillis()

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        val w = MeasureSpec.getSize(widthSpec)
        // 476 x 312 dp on Windows; in landscape never over 45% of the screen
        val small = Models.prefs(context).getString("panelSize", "normal") == "small"
        scale = minOf(w / 476f, resources.displayMetrics.heightPixels * (if (w > resources.displayMetrics.heightPixels) 0.34f else 0.45f) / 312f) * if (small) 0.82f else 1f
        setMeasuredDimension(w, ceil(312 * scale).toInt())
    }

    override fun onDraw(canvas: Canvas) {
        val w = (476 * scale).toInt()
        val h = ceil(312 * scale).toInt()
        if (w <= 0 || h <= 0) return
        val image = bitmap?.takeIf { it.width == w && it.height == h }
            ?: Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).also { bitmap = it }
        val now = SystemClock.uptimeMillis()
        var state = voice?.state ?: DEMO
        // "voice only": the language and the wave, without the words
        if (Models.prefs(context).getString("panelShows", "live") == "voice") state = state.substringBefore('\u001f')
        Native.panelDraw(shared, state, voice?.message ?: "", voice?.level ?: 0.4f,
            (now - (voice?.born ?: born)) / 1000f, voice?.paused ?: false, voice?.finishing ?: false, scale, image)
        offset = (width - w) / 2f
        canvas.drawBitmap(image, offset, 0f, null)
        if (voice != null || now - born < 2500) postInvalidateDelayed(33)
    }

    @Suppress("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        if (e.actionMasked == MotionEvent.ACTION_UP) {
            val button = Native.panelHit(shared, e.x - offset, e.y)
            if (button >= 0) hit(button)
        }
        return true
    }

    companion object {
        private val shared by lazy { Native.panelNew() }
        private const val DEMO = "English\u001fF0This\u001fF0is\u001fF0your\u001fF0dictation\u001fF0panel\u001fF0سلام\u001fF0دنیا"
    }
}
