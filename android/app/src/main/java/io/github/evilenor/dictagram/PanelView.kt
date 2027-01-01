package io.github.evilenor.dictagram

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Shader
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.os.Process
import android.os.SystemClock
import android.util.Log
import android.view.MotionEvent
import android.view.View
import android.view.accessibility.AccessibilityNodeProvider
import kotlin.math.ceil

/** The height, in dp, of the toolbar above the keys. */
fun toolbarDp(context: Context) =
    if (context.resources.displayMetrics.run { widthPixels > heightPixels }) 36f else 42f

/**
 * The Windows dictation popup, drawn by the same Rust code into a picture and floating above the keyboard.
 * The picture is drawn on a thread of its own, so that keys and buttons answer at once however long a frame
 * takes on this phone; the view only shows the latest one. The keyboard stays as it is; only the popup's own
 * buttons take touches from what lies under it.
 */
class PanelView(context: Context, private val voice: Voice?, private val hit: (Int) -> Unit) : View(context) {
    /** the picture on screen, and the one the next frame is drawn into */
    private var front: Bitmap? = null
    private var back: Bitmap? = null
    /** the buttons of the picture on screen, by their place in overlay::Hit */
    private var buttons = emptyList<Pair<Int, RectF>>()
    /** a frame is being drawn, or one is waiting for its time, or something changed while one was being drawn */
    private var drawing = false
    private var due = false
    private var stale = false
    /** counts the dictations, so that a frame of the one before is never shown */
    private var opening = 0
    private var started = 0L
    private var fresh = true
    private var moving = false
    private var opened = 0L
    private var copiedAt = 0L
    /** time spent paused: the clock stands still meanwhile */
    private var held = 0L
    private var heldSince = 0L
    /** what one frame costs here, and the frames since it was last written down */
    private var cost = 0f
    private var frames = 0
    private val dusk = Paint()
    private var duskAt = Int.MIN_VALUE
    private val spoken = Spoken(this, ::parts)
    /** what the screen reader was last told about */
    private var said: String? = null
    private val next = Runnable {
        due = false
        frame()
    }

    init {
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
        if (voice == null) contentDescription = Tongue.tr("Preview of the dictation popup")
    }

    private val wide get() = resources.displayMetrics.run { widthPixels > heightPixels }

    /** pixels in one dp of the popup: smaller on a phone lying down, where height is short, and as chosen */
    private val scale get() = resources.displayMetrics.density * (if (wide) 0.75f else 1f) *
        panelScale(Models.prefs(context).getString("panelSize", "normal") ?: "normal")

    /** how far the empty room under the recording bar reaches down over the toolbar */
    val overlap get() = (40 * scale).toInt()

    /** English name of the language the words are translated into, "" for none */
    var target = ""
        set(value) {
            field = value
            translated = ""
        }
    var translated = ""
        set(value) {
            field = value
            if (front != null) frame()
        }

    /** y of the highest thing drawn: touches above it belong to the app */
    var reach = 0
        private set

    /** A new dictation begins. */
    fun open(language: String) {
        opening++
        removeCallbacks(next)
        due = false
        back = back ?: front
        front = null
        buttons = emptyList()
        moving = Motion.on(context)
        opened = SystemClock.uptimeMillis()
        fresh = true
        copiedAt = 0
        held = 0
        heldSince = 0
        target = language
        said = null
        invalidate()
    }

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        // room for the longest text there can be, so the words grow upward and the window never moves
        val tall = if (voice == null) 230 else if (wide) 236 else 302
        setMeasuredDimension(MeasureSpec.getSize(widthSpec), ceil(tall * scale).toInt())
    }

    /** Has the next frame drawn, away from this thread. */
    private fun frame() {
        removeCallbacks(next)
        due = false
        val w = width
        val h = height
        if (w <= 0 || h <= 0) return
        if (drawing) {
            stale = true
            return
        }
        val now = SystemClock.uptimeMillis()
        if (voice?.paused == true) {
            if (heldSince == 0L) heldSince = now
        } else if (heldSince != 0L) {
            held += now - heldSince
            heldSince = 0
        }
        val until = if (heldSince != 0L) heldSince else now
        val spokenFor = if (voice == null) 0 else maxOf(0L, until - voice.born - held).toInt()
        val age = if (voice == null) 1f else if (fresh) 0f else (now - opened) / 1000f
        fresh = false

        // all of it is read here: the drawing thread must not look at what this one changes
        var state = voice?.state ?: DEMO
        // "voice only": the language and the wave, without the words
        if (Models.prefs(context).getString("panelShows", "live") == "voice") state = state.substringBefore('\u001f')
        val into = if (voice == null) "" else Translation.target(context)
        val message = voice?.message ?: ""
        val level = voice?.level ?: 0.4f
        val paused = voice?.paused ?: false
        val finishing = voice?.finishing ?: false
        val copied = copiedAt != 0L && now - copiedAt < 1200
        val motion = voice == null || moving
        val size = scale
        val lines = if (wide) 1f else 3f
        val name = target
        val code = into.uppercase(java.util.Locale.ROOT)
        val other = translated
        val image = back?.takeIf { it.width == w && it.height == h }
            ?: Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        back = null
        drawing = true
        stale = false
        started = now
        val of = opening
        painter.post {
            val before = System.nanoTime()
            var top = 0
            var places: String? = null
            try {
                top = Native.panelDraw(
                    shared, state, message, level, age, spokenFor, paused, finishing, copied, motion, size, w / size,
                    lines, name, code, other, image,
                )
                places = Native.panelHits(shared)
            } catch (e: RuntimeException) {
                Log.w("Dictagram", e)
            }
            val took = (System.nanoTime() - before) / 1e6f
            ui.post { show(of, image, top, places, took) }
        }
    }

    /** A frame is ready: [places] is null when it could not be drawn. */
    private fun show(of: Int, image: Bitmap, top: Int, places: String?, took: Float) {
        drawing = false
        // of the dictation before: this one's first frame is still to come
        if (of != opening || places == null) {
            back = image
            if (of != opening) frame()
            return
        }
        back = front
        front = image
        reach = top
        buttons = read(places)
        cost = if (cost == 0f) took else cost * 0.9f + took * 0.1f
        if (voice != null) {
            if (++frames % 90 == 0) Log.i("Dictagram", "panel: ${cost.toInt()} ms a frame, one every ${pace()} ms")
            tellChanges(voice)
        }
        invalidate()
        if (stale) frame()
    }

    /**
     * Ms from one frame to the next: as often as the screen shows one where a frame is cheap, and seldom enough on
     * a slower phone that drawing leaves the recognizer its share.
     */
    private fun pace(): Long {
        val screen = 1000f / (display?.refreshRate?.takeIf { it > 0f } ?: 60f)
        // with few cores the recognizer and the drawing meet on the same ones
        val spare = if (Runtime.getRuntime().availableProcessors() >= 8) 1.5f else 2.5f
        return (cost * spare).coerceIn(minOf(screen, SLOWEST), SLOWEST).toLong()
    }

    override fun onDraw(canvas: Canvas) {
        if (width <= 0 || height <= 0) return
        val image = front?.takeIf { it.width == width && it.height == height }
        if (image != null) {
            val age = SystemClock.uptimeMillis() - opened
            if (voice != null) dusk(canvas, if (moving) minOf(1f, age / 250f) else 1f)
            canvas.drawBitmap(image, 0f, 0f, null)
        }
        // the next frame is asked for by showing this one, so nothing is drawn while nothing is seen
        if (!drawing && !due && (image == null || voice != null)) {
            due = true
            val wait = if (image == null) 0L else started + pace() - SystemClock.uptimeMillis()
            postDelayed(next, maxOf(0L, wait))
        }
    }

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        removeCallbacks(next)
        due = false
    }

    /** A soft dusk behind the popup, so that what lies under it does not read through. */
    private fun dusk(canvas: Canvas, amount: Float) {
        val top = reach - 88 * scale
        if (reach != duskAt) {
            duskAt = reach
            dusk.shader = LinearGradient(0f, top, 0f, reach + 8 * scale, 0, 0x8A000000.toInt(), Shader.TileMode.CLAMP)
        }
        dusk.alpha = (255 * amount).toInt()
        canvas.drawRect(0f, top, width.toFloat(), height.toFloat(), dusk)
    }

    override fun getAccessibilityNodeProvider(): AccessibilityNodeProvider = spoken

    override fun onHoverEvent(e: MotionEvent): Boolean {
        if (!spoken.on) return super.onHoverEvent(e)
        // low down, beside the buttons, the toolbar under the popup is what gets explored
        return spoken.hover(e) || e.y < height - overlap
    }

    /** The screen reader asks again when the buttons change; an error is also said aloud, as recording has ended. */
    private fun tellChanges(voice: Voice) {
        val message = voice.message
        val now = "$message|${voice.paused}|${voice.finishing}"
        if (now == said) return
        said = now
        spoken.changed()
        if (message.isNotEmpty() && spoken.on) announceForAccessibility(message)
    }

    /** The words, and over them the buttons of the frame on screen. */
    private fun parts(): List<Part> {
        val voice = voice ?: return emptyList()
        val language = voice.state.substringBefore('\u001f')
        val all = ArrayList<Part>(8)
        val words = voice.message.ifEmpty {
            listOf(voice.text(), translated).filter { it.isNotBlank() }.joinToString("\n")
        }
        if (words.isNotBlank()) all.add(Part(WORDS_ID, Rect(0, reach, width, height - overlap), words))
        for ((which, at) in buttons) {
            if (all.any { it.id == which }) continue
            val name = KeyNames.button(which, language, voice.message.isNotEmpty(), voice.paused, voice.finishing, target)
            all.add(Part(which, Rect(at.left.toInt(), at.top.toInt(), at.right.toInt(), at.bottom.toInt()), name,
                click = { press(which) }))
        }
        return all
    }

    /** "which,x,y,wide,high;" for each button, as the drawing side writes them. */
    private fun read(places: String): List<Pair<Int, RectF>> = places.split(';').mapNotNull { record ->
        val numbers = record.split(',')
        if (numbers.size != 5) return@mapNotNull null
        val (x, y, w, h) = numbers.drop(1).map { it.toFloat() }
        numbers[0].toInt() to RectF(x, y, x + w, y + h)
    }

    private fun buttonAt(x: Float, y: Float) = buttons.firstOrNull { it.second.contains(x, y) }?.first ?: -1

    private fun press(button: Int) {
        if (button == 3) copiedAt = SystemClock.uptimeMillis()
        hit(button)
        // what the press changed is drawn now, not at the next frame's time
        if (visibility == VISIBLE) frame()
        spoken.changed()
    }

    @Suppress("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        // a touch beside the buttons, low down, belongs to the toolbar under the popup
        if (e.actionMasked == MotionEvent.ACTION_DOWN) {
            return e.y < height - overlap || buttonAt(e.x, e.y) >= 0
        }
        if (e.actionMasked == MotionEvent.ACTION_UP) {
            val button = buttonAt(e.x, e.y)
            if (button >= 0) press(button)
        }
        return true
    }

    private companion object {
        /** the id of the words for a screen reader, past any button's */
        const val WORDS_ID = 100
        /** ms between frames on the slowest phone: still 20 a second */
        const val SLOWEST = 50f
        /** one thread draws every popup's frames, and only it touches the drawing side's state */
        val painter by lazy {
            Handler(HandlerThread("popup", Process.THREAD_PRIORITY_DISPLAY).apply { start() }.looper)
        }
        val shared by lazy { Native.panelNew() }
        val ui = Handler(Looper.getMainLooper())
        const val DEMO = "English\u001fF0This\u001fF0is\u001fF0the\u001fF0dictation\u001fF0popup\u001fF0سلام\u001fF0دنیا"
    }
}
