package io.github.evilenor.dictagram

import android.accessibilityservice.AccessibilityService
import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.RectF
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.Settings
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import android.util.Log
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityWindowInfo
import android.widget.Toast

// Translating what is on the screen: the words of the app in front are read when asked for (and only then),
// translated on this phone, and laid over the originals. Nothing is kept and nothing is sent.

/** One piece of text on the screen: where it stands, what it says, and what it says translated. */
private class Piece(val text: String, val box: Rect, val from: String) {
    var out: String? = null
}

class ScreenReader : AccessibilityService() {
    companion object {
        /** the running service; null while the person has not turned it on */
        var live: ScreenReader? = null
            private set

        /** Android draws this kind of overlay from 5.1 on */
        val possible get() = Build.VERSION.SDK_INT >= 22

        fun enabled(c: Context) = live != null || Settings.Secure.getString(c.contentResolver,
            Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES).orEmpty().contains("${c.packageName}/")

        private const val MOST = 60
    }

    private val handler = Handler(Looper.getMainLooper())
    private var cover: Cover? = null
    private var translator: Translator? = null
    private var shown = 0L

    override fun onServiceConnected() {
        live = this
    }

    override fun onDestroy() {
        close()
        live = null
        super.onDestroy()
    }

    override fun onInterrupt() = close()

    /** The screen moved on: the laid-over words would stand over something else. */
    override fun onAccessibilityEvent(event: AccessibilityEvent) {
        if (cover == null || event.packageName == packageName) return
        if (SystemClock.uptimeMillis() - shown > 700) close()
    }

    /** Called by the keyboard as it leaves the screen. */
    fun translate() {
        close()
        // read once the keyboard is gone, so what it covered is there to be read
        handler.postDelayed({ read() }, 450)
    }

    private fun say(text: String) = Toast.makeText(this, Tongue.tr(text), Toast.LENGTH_LONG).show()

    private fun read() {
        if (!possible) return
        val to = Translation.screenTarget(this)
        val found = ArrayList<Piece>()
        val roots = windows.filter { it.type == AccessibilityWindowInfo.TYPE_APPLICATION }.mapNotNull { it.root }
            .ifEmpty { listOfNotNull(rootInActiveWindow) }
        for (root in roots) collect(root, found, 0)
        val others = found.filter { it.from != to }
        val ready = others.filter { Translation.ready(this, it.from, to) }
        Log.i("Dictagram", "screen: ${found.size} pieces, ${ready.size} to translate into $to")
        if (ready.isEmpty()) {
            return say(
                if (others.isEmpty()) Tongue.format("Nothing here to translate into %s", Models.name(to))
                else Tongue.format("Download %s and %s translation first", Models.name(others.first().from),
                    Models.name(to))
            )
        }
        show(ready, to)
    }

    private fun collect(node: AccessibilityNodeInfo, into: MutableList<Piece>, depth: Int) {
        if (into.size >= MOST || depth > 60 || node.isPassword) return
        if (node.isVisibleToUser) {
            // some apps draw their messages themselves and only describe them
            val text = (node.text ?: node.contentDescription?.takeIf { node.childCount == 0 && it.length > 40 })
                ?.toString()?.trim().orEmpty()
            if (text.length > 1) {
                val from = Languages.guess(text)
                val box = Rect()
                node.getBoundsInScreen(box)
                if (from.isNotEmpty() && box.width() > 0 && box.height() > 0) {
                    into.add(Piece(text.take(600), box, from))
                }
            }
        }
        for (i in 0 until node.childCount) collect(node.getChild(i) ?: continue, into, depth + 1)
    }

    private fun show(pieces: List<Piece>, to: String) {
        val view = Cover(this, pieces) { close() }
        val params = WindowManager.LayoutParams(
            WindowManager.LayoutParams.MATCH_PARENT, WindowManager.LayoutParams.MATCH_PARENT,
            WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or
                WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
            PixelFormat.TRANSLUCENT,
        )
        try {
            (getSystemService(Context.WINDOW_SERVICE) as WindowManager).addView(view, params)
        } catch (e: RuntimeException) {
            Log.w("Dictagram", "screen cover: $e")
            return say("This screen cannot be covered")
        }
        cover = view
        shown = SystemClock.uptimeMillis()
        val work = Translator(this)
        translator = work
        var waiting = pieces.size
        // one language after the other, so that each is loaded once
        for (piece in pieces.sortedBy { it.from }) {
            work.translate(piece.from, to, piece.text) { out ->
                if (cover !== view) return@translate
                piece.out = out
                waiting--
                view.waiting = waiting
                view.invalidate()
                if (waiting == 0) Log.i("Dictagram", "screen: ${pieces.count { it.out != null }} translated")
            }
        }
    }

    private fun close() {
        handler.removeCallbacksAndMessages(null)
        cover?.let { (getSystemService(Context.WINDOW_SERVICE) as WindowManager).removeView(it) }
        cover = null
        translator?.release()
        translator = null
    }
}

/** The translations, each over the words it came from; a tap anywhere takes them away. */
@SuppressLint("ViewConstructor", "ClickableViewAccessibility")
private class Cover(context: Context, private val pieces: List<Piece>, private val done: () -> Unit) : View(context) {
    var waiting = pieces.size
    private val dp = resources.displayMetrics.density
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val words = TextPaint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFFF5F5F7.toInt() }
    private val box = RectF()
    private val at = IntArray(2)
    /** the layout of each translation, made once */
    private val laid = HashMap<Piece, StaticLayout>()

    init {
        contentDescription = Tongue.tr("Translation of the screen. Tap to close")
        setOnClickListener { done() }
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (event.action == MotionEvent.ACTION_UP) performClick()
        return true
    }

    /** As large as fits where the original stood, never under 10 sp. */
    @Suppress("DEPRECATION")
    private fun layout(piece: Piece, text: String): StaticLayout = laid.getOrPut(piece) {
        val sp = resources.displayMetrics.scaledDensity
        val wide = maxOf(piece.box.width(), (96 * dp).toInt())
        var size = minOf(16f, piece.box.height() / sp * 0.72f).coerceAtLeast(10f)
        var made: StaticLayout
        do {
            words.textSize = size * sp
            made = StaticLayout(text, TextPaint(words), wide, Layout.Alignment.ALIGN_NORMAL, 1f, 0f, false)
            size -= 1f
        } while (made.height > piece.box.height() + 4 * dp && size >= 10f)
        made
    }

    override fun onDraw(canvas: Canvas) {
        canvas.drawColor(0x33000000)
        // boxes are told in screen places; this view may not start at the screen's corner
        getLocationOnScreen(at)
        canvas.save()
        canvas.translate(-at[0].toFloat(), -at[1].toFloat())
        for (piece in pieces) {
            val text = piece.out
            if (text == null) {
                paint.style = Paint.Style.STROKE
                paint.strokeWidth = dp
                paint.color = 0x88FFFFFF.toInt()
                box.set(piece.box)
                canvas.drawRoundRect(box, 6 * dp, 6 * dp, paint)
                continue
            }
            val made = layout(piece, text)
            val x = minOf(piece.box.left.toFloat(), at[0] + width - made.width - 4 * dp).coerceAtLeast(4 * dp)
            val y = piece.box.top.toFloat()
            box.set(x - 4 * dp, y - 2 * dp, x + made.width + 4 * dp,
                y + maxOf(made.height, piece.box.height()) + 2 * dp)
            paint.style = Paint.Style.FILL
            paint.color = 0xF7101012.toInt()
            canvas.drawRoundRect(box, 7 * dp, 7 * dp, paint)
            canvas.save()
            canvas.translate(x, y)
            made.draw(canvas)
            canvas.restore()
        }
        canvas.restore()
        // what is going on, and the way out
        val note = if (waiting > 0) Tongue.format("Translating, %d left \u2022 tap to close", waiting)
        else Tongue.tr("Tap anywhere to close")
        words.textSize = 13 * resources.displayMetrics.scaledDensity
        val wide = words.measureText(note) + 32 * dp
        box.set((width - wide) / 2, height - 96 * dp, (width + wide) / 2, height - 60 * dp)
        paint.style = Paint.Style.FILL
        paint.color = 0xF2000000.toInt()
        canvas.drawRoundRect(box, 18 * dp, 18 * dp, paint)
        paint.style = Paint.Style.STROKE
        paint.strokeWidth = dp
        paint.color = 0x44FFFFFF
        canvas.drawRoundRect(box, 18 * dp, 18 * dp, paint)
        canvas.drawText(note, box.left + 16 * dp, box.centerY() - (words.ascent() + words.descent()) / 2, words)
    }
}
