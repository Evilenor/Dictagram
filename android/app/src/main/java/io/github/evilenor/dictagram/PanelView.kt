package io.github.evilenor.dictagram

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.os.SystemClock
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import android.view.MotionEvent
import android.view.View
import java.util.Locale

/**
 * The dictation popup, after Telegram's (docs/session/telegram/ref-*.png): no panel behind it, only
 * pieces floating over the app: pills, a text box that grows upward, and a bar with a large send button.
 */
class PanelView(context: Context, private val voice: Voice?, private val hit: (Int) -> Unit) : View(context) {
    private val dp = resources.displayMetrics.density
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
    }
    private val words = TextPaint(Paint.ANTI_ALIAS_FLAG).apply { textSize = 16 * dp }
    private val icons = Icons()
    private val born = SystemClock.uptimeMillis()
    private val targets = ArrayList<Pair<RectF, Int>>()
    private var swell = 0f
    private var laid: StaticLayout? = null
    private var laidFor = ""

    private val lines get() = if (resources.displayMetrics.run { widthPixels > heightPixels }) 1 else 3

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        // room for the tallest text box, so it grows upward and the window never jumps
        setMeasuredDimension(MeasureSpec.getSize(widthSpec), ((168 + lines * 23) * dp).toInt())
    }

    private fun fill(c: Canvas, r: RectF, round: Float, color: Int = FILL) {
        paint.style = Paint.Style.FILL
        paint.color = color
        c.drawRoundRect(r, round, round, paint)
    }

    private fun dot(c: Canvas, x: Float, y: Float, r: Float, color: Int) =
        fill(c, RectF(x - r, y - r, x + r, y + r), r, color)

    private fun label(c: Canvas, value: String, x: Float, y: Float, color: Int, align: Paint.Align = Paint.Align.LEFT) {
        paint.textSize = 15 * dp
        paint.color = color
        paint.textAlign = align
        c.drawText(value, x, y - (paint.ascent() + paint.descent()) / 2, paint)
    }

    private fun button(r: RectF, code: Int) = targets.add(r to code)

    private fun around(x: Float, y: Float, r: Float) = RectF(x - r, y - r, x + r, y + r)

    override fun onDraw(canvas: Canvas) {
        targets.clear()
        val now = SystemClock.uptimeMillis()
        val w = width.toFloat()
        val said = if (voice == null) "\u0633\u0644\u0627\u0645! This is the dictation popup." else voice.text()
        val message = voice?.message ?: ""
        val hidden = said.isBlank() || Models.prefs(context).getString("panelShows", "live") == "voice"

        // the bar: time, Cancel, and the send button over its end
        val cy = height - 42 * dp
        fill(canvas, RectF(10 * dp, cy - 24 * dp, w - 10 * dp, cy + 24 * dp), 24 * dp)
        val tenths = (now - (voice?.born ?: born)) / 100
        val blink = voice?.paused != true && tenths % 10 >= 5
        dot(canvas, 32 * dp, cy, 5 * dp, if (blink) 0x66E5534B else 0xFFE5534B.toInt())
        label(canvas, String.format(Locale.US, "%d:%02d,%d", tenths / 600, tenths / 10 % 60, tenths % 10),
            46 * dp, cy, Palette.TEXT)
        label(canvas, "Cancel", w / 2, cy, Palette.LINK, Paint.Align.CENTER)
        button(RectF(w / 2 - 56 * dp, cy - 24 * dp, w / 2 + 56 * dp, cy + 24 * dp), 5)
        val send = w - 46 * dp
        swell += ((voice?.level ?: 0.4f).coerceIn(0f, 1f) - swell) * 0.3f
        dot(canvas, send, cy, (36 + 6 * swell) * dp, 0x553B8BF4)
        dot(canvas, send, cy, 35 * dp, Palette.BLUE_TOP)
        icons.draw(canvas, if (voice?.finishing == true) "done" else "send", send, cy, 28 * dp, -1)
        button(around(send, cy, 40 * dp), 2)

        // the words, the last lines of them
        val left = 10 * dp
        val right = w - 62 * dp
        val wide = (right - left - 32 * dp).toInt().coerceAtLeast(1)
        val shown = message.ifEmpty { if (hidden) "Listening\u2026" else said }
        words.color = if (message.isEmpty() && hidden) Palette.GREY else Palette.TEXT
        if (laid == null || laidFor != shown || laid!!.width != wide) {
            laid = StaticLayout(shown, words, wide, Layout.Alignment.ALIGN_NORMAL, 1.1f, 0f, false)
            laidFor = shown
        }
        val text = laid!!
        val first = (text.lineCount - lines).coerceAtLeast(0)
        val high = (text.height - text.getLineTop(first)).toFloat()
        val bottom = cy - 46 * dp
        val box = RectF(left, bottom - maxOf(50 * dp, high + 26 * dp), right, bottom)
        fill(canvas, box, 22 * dp)
        paint.style = Paint.Style.STROKE
        for ((thick, color) in listOf(6f to 0x333B8BF4, 1.5f to Palette.BLUE_TOP)) {
            paint.strokeWidth = thick * dp
            paint.color = color
            canvas.drawRoundRect(box, 22 * dp, 22 * dp, paint)
        }
        canvas.save()
        canvas.translate(left + 16 * dp, box.centerY() - high / 2)
        canvas.clipRect(0f, 0f, wide.toFloat(), high)
        canvas.translate(0f, -text.getLineTop(first).toFloat())
        text.draw(canvas)
        canvas.restore()

        // pause, beside the box
        val px = w - 34 * dp
        val py = box.bottom - 25 * dp
        dot(canvas, px, py, 19 * dp, FILL)
        if (voice?.paused == true) icons.draw(canvas, "right", px, py, 22 * dp, Palette.TEXT)
        else for (side in listOf(-5f, 2f)) {
            fill(canvas, RectF(px + side * dp, py - 7 * dp, px + (side + 3) * dp, py + 7 * dp), dp, Palette.TEXT)
        }
        button(around(px, py, 24 * dp), 4)

        // settings, language and copy
        val y = box.top - 28 * dp
        dot(canvas, 30 * dp, y, 20 * dp, FILL)
        icons.draw(canvas, "gear", 30 * dp, y, 22 * dp, Palette.TEXT)
        button(around(30 * dp, y, 22 * dp), 0)
        var x = 58 * dp
        fun pill(icon: String, value: String, code: Int) {
            paint.textSize = 15 * dp
            val r = RectF(x, y - 20 * dp, x + paint.measureText(value) + 52 * dp, y + 20 * dp)
            fill(canvas, r, 20 * dp)
            icons.draw(canvas, icon, x + 21 * dp, y, 20 * dp, Palette.TEXT)
            label(canvas, value, x + 38 * dp, y, Palette.TEXT)
            button(r, code)
            x = r.right + 8 * dp
        }
        pill("globe", voice?.state?.substringBefore('\u001f')?.ifEmpty { null } ?: "Auto", 1)
        if (said.isNotBlank()) pill("clipboard", "Copy", 3)

        if (voice != null) postInvalidateDelayed(33)
    }

    @Suppress("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        if (e.actionMasked == MotionEvent.ACTION_UP) {
            targets.lastOrNull { it.first.contains(e.x, e.y) }?.let { hit(it.second) }
        }
        return true
    }

    private companion object {
        const val FILL = 0xF21C1D24.toInt()
    }
}
