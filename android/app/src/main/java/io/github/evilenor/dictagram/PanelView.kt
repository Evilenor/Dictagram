package io.github.evilenor.dictagram

import android.content.Context
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import android.os.SystemClock
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import android.view.MotionEvent
import android.view.View
import java.util.Locale

/** The height, in dp, of the row above the keys: the toolbar, or the recording bar that takes its place. */
fun toolbarDp(context: Context) =
    if (context.resources.displayMetrics.run { widthPixels > heightPixels }) 36f else 42f

/**
 * The dictation popup, after Telegram's (docs/session/telegram/ref-*.png), laid over the keyboard: the
 * toolbar turns into the recording bar, and above it float the words and three buttons. Nothing else is
 * drawn up there, so the app behind stays in sight and takes its own touches.
 */
class PanelView(context: Context, private val voice: Voice?, private val hit: (Int) -> Unit) : View(context) {
    private val dp = resources.displayMetrics.density
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
    }
    private val edge = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val said = Block(TextPaint(Paint.ANTI_ALIAS_FLAG).apply { textSize = 16 * dp }, dp)
    private val heard = Block(TextPaint(Paint.ANTI_ALIAS_FLAG).apply { textSize = 16 * dp }, dp)
    private val icons = Icons()
    private val box = RectF()
    private val bar = RectF()
    private val play = Path()
    private val targets = ArrayList<Pair<RectF, Int>>()
    private var glow: Shader? = null
    private var glowWidth = 0f
    private var theme = Theme(context)
    private var moving = false
    private var opened = 0L
    private var copiedAt = 0L
    /** time spent paused: the clock stands still meanwhile */
    private var held = 0L
    private var heldSince = 0L
    private var swell = 0f

    /** English name of the language the words are translated into, "" for none */
    var target = ""
        set(value) {
            field = value
            translated = ""
        }
    var translated = ""
        set(value) {
            field = value
            invalidate()
        }

    /** y of the highest thing drawn: touches above it belong to the app */
    var reach = 0
        private set

    private val wide get() = resources.displayMetrics.run { widthPixels > heightPixels }

    /** A new dictation begins. */
    fun open(language: String) {
        theme = Theme(context)
        moving = Motion.on(context)
        opened = SystemClock.uptimeMillis()
        copiedAt = 0
        held = 0
        heldSince = 0
        swell = 0f
        target = language
        invalidate()
    }

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        // room for the longest text there can be, so the words grow upward and the window never moves
        val tall = if (voice == null) 170 else if (wide) 180 else 244
        setMeasuredDimension(MeasureSpec.getSize(widthSpec), (tall * dp).toInt())
    }

    private fun fill(c: Canvas, r: RectF, round: Float, color: Int) {
        paint.style = Paint.Style.FILL
        paint.color = color
        c.drawRoundRect(r, round, round, paint)
    }

    private fun dot(c: Canvas, x: Float, y: Float, r: Float, color: Int) {
        paint.style = Paint.Style.FILL
        paint.color = color
        c.drawCircle(x, y, r, paint)
    }

    private fun label(c: Canvas, value: String, x: Float, y: Float, color: Int, size: Float,
        align: Paint.Align = Paint.Align.LEFT) {
        paint.style = Paint.Style.FILL
        paint.textSize = size * dp
        paint.color = color
        paint.textAlign = align
        c.drawText(value, x, y - (paint.ascent() + paint.descent()) / 2, paint)
    }

    private fun button(r: RectF, code: Int) = targets.add(r to code)

    private fun around(x: Float, y: Float, r: Float) = RectF(x - r, y - r, x + r, y + r)

    private fun mix(from: Float, to: Float, t: Float) = from + (to - from) * t

    override fun onDraw(canvas: Canvas) {
        targets.clear()
        val now = SystemClock.uptimeMillis()
        val w = width.toFloat()
        val row = (toolbarDp(context) * dp).toInt()
        val rowTop = (height - row).toFloat()
        val mid = rowTop + row / 2f
        // 0 to 1 while the toolbar turns into the recording bar, out of the microphone key
        val t = if (voice == null || !moving) 1f else Motion.out((now - opened) / 220f)
        val mic = w * 3.5f / 6

        paint.style = Paint.Style.FILL
        paint.color = theme.back
        canvas.drawRect(0f, rowTop, w, height.toFloat(), paint)
        bar.set(mix(mic - 20 * dp, 6 * dp, t), rowTop + 2 * dp, mix(mic + 20 * dp, w - 6 * dp, t), height - 2 * dp)
        fill(canvas, bar, bar.height() / 2, if (theme.dark) FILL else -1)

        // the send button stands out of the bar, and the voice swells around it
        val sendR = mix(17f, if (wide) 24f else 28f, t) * dp
        val sendX = mix(mic, w - 34 * dp, t)
        val sendY = mix(mid, height - (if (wide) 24 else 28) * dp, t)
        val level = (voice?.level ?: 0f).coerceIn(0f, 1f)
        swell += (level - swell) * (if (level > swell) 0.45f else 0.14f)
        dot(canvas, sendX, sendY, sendR + (4 + 30 * swell) * dp, HALO)

        if (t > 0.6f) {
            if (voice?.paused == true) {
                if (heldSince == 0L) heldSince = now
            } else if (heldSince != 0L) {
                held += now - heldSince
                heldSince = 0
            }
            val until = if (heldSince != 0L) heldSince else now
            val tenths = if (voice == null) 0L else maxOf(0L, until - voice.born - held) / 100
            val blink = voice?.paused != true && tenths % 10 >= 5
            dot(canvas, 27 * dp, mid, 9 * dp, 0x33E5604D)
            dot(canvas, 27 * dp, mid, 5 * dp, if (blink) 0x66E5604D else 0xFFE5604D.toInt())
            label(canvas, String.format(Locale.US, "%d:%02d,%d", tenths / 600, tenths / 10 % 60, tenths % 10),
                41 * dp, mid, theme.text, 15f)
            label(canvas, "Cancel", w / 2, mid, Palette.LINK, 15f, Paint.Align.CENTER)
            button(RectF(w / 2 - 52 * dp, rowTop, w / 2 + 52 * dp, height.toFloat()), 5)

            val px = w - 92 * dp
            dot(canvas, px, mid, 16 * dp, theme.key)
            if (voice?.paused == true) {
                play.rewind()
                play.moveTo(px - 4 * dp, mid - 7 * dp)
                play.lineTo(px + 7 * dp, mid)
                play.lineTo(px - 4 * dp, mid + 7 * dp)
                play.close()
                paint.color = theme.faint
                canvas.drawPath(play, paint)
            } else for (side in listOf(-5f, 1.5f)) {
                box.set(px + side * dp, mid - 6.5f * dp, px + (side + 3.5f) * dp, mid + 6.5f * dp)
                fill(canvas, box, 1.5f * dp, theme.faint)
            }
            button(around(px, mid, 21 * dp), 4)
        }

        canvas.save()
        canvas.translate(0f, (1 - t) * 14 * dp)
        floating(canvas, w, rowTop, now)
        canvas.restore()

        dot(canvas, sendX, sendY, sendR, SEND)
        val done = voice?.finishing == true
        icons.draw(canvas, if (done) "done" else "send", sendX + dp, sendY, sendR * 0.86f, -1, filled = !done)
        button(around(sendX, sendY, sendR + 6 * dp), 2)

        // smooth while it opens, easy on a weak phone afterwards
        if (voice != null && isShown) postInvalidateDelayed(if (t < 1f) 16 else 33)
    }

    /** The words and the three buttons above them. */
    private fun floating(c: Canvas, w: Float, rowTop: Float, now: Long) {
        val spoken = if (voice == null) "\u0633\u0644\u0627\u0645! This is the dictation popup." else voice.text()
        val message = voice?.message ?: ""
        val quiet = spoken.isBlank() || Models.prefs(context).getString("panelShows", "live") == "voice"
        val left = 10 * dp
        val right = w - 10 * dp
        val inner = (right - left - 32 * dp).toInt().coerceAtLeast(1)

        said.paint.color = if (message.isEmpty() && quiet) Palette.GREY else Palette.TEXT
        said.lay(message.ifEmpty { if (quiet) "Listening\u2026" else spoken }, inner, if (wide) 1 else 3)
        val other = translated.isNotEmpty() && message.isEmpty()
        if (other) {
            heard.paint.color = Palette.LINK
            heard.lay(translated, inner, if (wide) 1 else 2)
        }
        val content = said.height + if (other) heard.height + 9 * dp else 0f
        val bottom = rowTop - 8 * dp
        box.set(left, bottom - maxOf(42 * dp, content + 22 * dp), right, bottom)
        fill(c, box, 20 * dp, FILL)
        if (glow == null || glowWidth != w) {
            glowWidth = w
            glow = LinearGradient(left, 0f, right, 0f,
                intArrayOf(0xFF2E9BC4.toInt(), 0xFF3B7FE0.toInt(), 0xFF6A5ACF.toInt()), null, Shader.TileMode.CLAMP)
            edge.shader = glow
        }
        fun rim(thick: Float, alpha: Int) {
            edge.strokeWidth = thick * dp
            edge.alpha = alpha
            c.drawRoundRect(box, 20 * dp, 20 * dp, edge)
        }
        rim(7f, 0x24)
        rim(3.5f, 0x40)
        rim(1.2f, 0xFF)

        val start = box.centerY() - content / 2
        val listening = voice != null && message.isEmpty() && !quiet && !voice.finishing && !voice.paused
        said.draw(c, left + 16 * dp, start, if (listening && now / 500 % 2 == 0L) SEND else 0)
        if (other) {
            val y = start + said.height + 4.5f * dp
            paint.color = 0x22FFFFFF
            c.drawRect(left + 16 * dp, y, right - 16 * dp, y + dp, paint)
            heard.draw(c, left + 16 * dp, start + said.height + 9 * dp, 0)
        }

        // settings, language, translation and copy
        val y = box.top - 27 * dp
        reach = (box.top - 46 * dp).toInt()
        dot(c, left + 18 * dp, y, 18 * dp, FILL)
        icons.draw(c, "gear", left + 18 * dp, y, 21 * dp, Palette.TEXT)
        button(around(left + 18 * dp, y, 22 * dp), 0)

        val language = voice?.state?.substringBefore('\u001f')?.ifEmpty { null } ?: "Auto"
        val into = target.ifEmpty { "Translate" }
        paint.textSize = 15.5f * dp
        val chevrons = paint.measureText(language) + paint.measureText(into) + (10 + 36 + 8 + 63 + 8 + 63 + 8 + 36) * dp <= w
        var x = left + 44 * dp
        fun pill(icon: String, value: String, color: Int, code: Int) {
            paint.textSize = 15.5f * dp
            val r = RectF(x, y - 18 * dp, x + paint.measureText(value) + (if (chevrons) 63 else 48) * dp, y + 18 * dp)
            fill(c, r, 18 * dp, FILL)
            icons.draw(c, icon, x + 21 * dp, y, 18 * dp, color)
            label(c, value, x + 36 * dp, y, color, 15.5f)
            if (chevrons) icons.draw(c, "up", r.right - 17 * dp, y, 15 * dp, color)
            button(r, code)
            x = r.right + 8 * dp
        }
        pill("globe", language, Palette.TEXT, 1)
        pill("translate", into, if (target.isEmpty()) Palette.TEXT else Palette.LINK, 6)
        if (spoken.isNotBlank() && x + 36 * dp <= w) {
            dot(c, x + 18 * dp, y, 18 * dp, FILL)
            val copied = copiedAt != 0L && now - copiedAt < 1200
            icons.draw(c, if (copied) "done" else "clipboard", x + 18 * dp, y, 19 * dp, Palette.TEXT)
            button(around(x + 18 * dp, y, 20 * dp), 3)
        }
    }

    @Suppress("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        if (e.actionMasked == MotionEvent.ACTION_UP) {
            targets.lastOrNull { it.first.contains(e.x, e.y) }?.let {
                if (it.second == 3) copiedAt = SystemClock.uptimeMillis()
                hit(it.second)
            }
        }
        return true
    }

    /** The last lines of a text, wrapped; laid out again only when it changes. */
    private class Block(val paint: TextPaint, private val dp: Float) {
        private var layout: StaticLayout? = null
        private var text = ""
        private var first = 0
        var height = 0f
            private set

        @Suppress("DEPRECATION")
        fun lay(value: String, width: Int, lines: Int) {
            var l = layout
            if (l == null || text != value || l.width != width) {
                text = value
                l = StaticLayout(value, paint, width, Layout.Alignment.ALIGN_NORMAL, 1.1f, 0f, false)
                layout = l
            }
            first = maxOf(0, l.lineCount - lines)
            height = (l.height - l.getLineTop(first)).toFloat()
        }

        /** [cursor] is the color of the mark after the last word, 0 for none. */
        fun draw(c: Canvas, x: Float, y: Float, cursor: Int) {
            val l = layout ?: return
            val from = l.getLineTop(first).toFloat()
            c.save()
            c.translate(x, y - from)
            c.clipRect(-3 * dp, from, l.width + 3 * dp, from + height + 3 * dp)
            l.draw(c)
            if (cursor != 0) {
                val last = l.lineCount - 1
                val at = l.getPrimaryHorizontal(text.length)
                val color = paint.color
                paint.color = cursor
                c.drawRect(at - dp, l.getLineTop(last) + 2 * dp, at + dp * 0.5f, l.getLineBaseline(last) + 4 * dp, paint)
                paint.color = color
            }
            c.restore()
        }
    }

    private companion object {
        const val FILL = 0xFF1E1E20.toInt()   // opaque: the app's own text must not show through the words
        const val SEND = 0xFF229AF0.toInt()
        const val HALO = 0x59229AF0
    }
}
