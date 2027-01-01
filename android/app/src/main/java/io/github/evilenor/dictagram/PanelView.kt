package io.github.evilenor.dictagram

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.Shader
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
 * The Windows dictation popup, drawn by the same Rust code into a bitmap and floating above the keyboard.
 * The keyboard stays as it is; only the popup's own buttons take touches from what lies under it.
 */
class PanelView(context: Context, private val voice: Voice?, private val hit: (Int) -> Unit) : View(context) {
    private var bitmap: Bitmap? = null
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

    init {
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
        if (voice == null) contentDescription = "Preview of the dictation popup"
    }

    private val wide get() = resources.displayMetrics.run { widthPixels > heightPixels }

    /** pixels in one dp of the popup: smaller on a phone lying down, where height is short */
    private val scale get() = resources.displayMetrics.density * if (wide) 0.75f else 1f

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
            invalidate()
        }

    /** y of the highest thing drawn: touches above it belong to the app */
    var reach = 0
        private set

    /** A new dictation begins. */
    fun open(language: String) {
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

    override fun onDraw(canvas: Canvas) {
        if (width <= 0 || height <= 0) return
        val image = bitmap?.takeIf { it.width == width && it.height == height }
            ?: Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).also { bitmap = it }
        val now = SystemClock.uptimeMillis()
        if (voice?.paused == true) {
            if (heldSince == 0L) heldSince = now
        } else if (heldSince != 0L) {
            held += now - heldSince
            heldSince = 0
        }
        val until = if (heldSince != 0L) heldSince else now
        val spokenFor = if (voice == null) 0L else maxOf(0L, until - voice.born - held)
        val age = if (voice == null) 1f else if (fresh) 0f else (now - opened) / 1000f
        fresh = false

        var state = voice?.state ?: DEMO
        // "voice only": the language and the wave, without the words
        if (Models.prefs(context).getString("panelShows", "live") == "voice") state = state.substringBefore('\u001f')
        val into = if (voice == null) "" else Translation.target(context)
        val before = System.nanoTime()
        reach = Native.panelDraw(
            shared, state, voice?.message ?: "", voice?.level ?: 0.4f, age, spokenFor.toInt(),
            voice?.paused ?: false, voice?.finishing ?: false, copiedAt != 0L && now - copiedAt < 1200,
            voice == null || moving, scale, width / scale, if (wide) 1f else 3f,
            target, into.uppercase(java.util.Locale.ROOT), translated, image,
        )
        if (voice != null) tellChanges(voice)
        val took = (System.nanoTime() - before) / 1e6f
        cost = if (cost == 0f) took else cost * 0.9f + took * 0.1f
        if (voice != null) {
            if (++frames % 90 == 0) Log.i("Dictagram", "panel: ${cost.toInt()} ms a frame")
            dusk(canvas, if (moving) minOf(1f, age / 0.25f) else 1f)
        }
        canvas.drawBitmap(image, 0f, 0f, null)
        // drawing takes at most a quarter of one core: a slow phone's recognizer needs the rest
        if (voice != null && isShown) postInvalidateDelayed(if (age < 0.4f) 16 else (cost * 3).toLong().coerceIn(33, 80))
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

    /** The words, and over them the buttons of the last frame. */
    private fun parts(): List<Part> {
        val voice = voice ?: return emptyList()
        val language = voice.state.substringBefore('\u001f')
        val all = ArrayList<Part>(8)
        val words = voice.message.ifEmpty {
            listOf(voice.text(), translated).filter { it.isNotBlank() }.joinToString("\n")
        }
        if (words.isNotBlank()) all.add(Part(WORDS_ID, Rect(0, reach, width, height - overlap), words))
        for (record in Native.panelHits(shared).split(';')) {
            val numbers = record.split(',')
            if (numbers.size != 5) continue
            val which = numbers[0].toInt()
            if (all.any { it.id == which }) continue
            val (x, y, w, h) = numbers.drop(1).map { it.toFloat() }
            val name = KeyNames.button(which, language, voice.message.isNotEmpty(), voice.paused, voice.finishing, target)
            all.add(Part(which, Rect(x.toInt(), y.toInt(), (x + w).toInt(), (y + h).toInt()), name,
                click = { press(which) }))
        }
        return all
    }

    private fun press(button: Int) {
        if (button == 3) copiedAt = SystemClock.uptimeMillis()
        hit(button)
        invalidate()
        spoken.changed()
    }

    @Suppress("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        // a touch beside the buttons, low down, belongs to the toolbar under the popup
        if (e.actionMasked == MotionEvent.ACTION_DOWN) {
            return e.y < height - overlap || Native.panelHit(shared, e.x, e.y) >= 0
        }
        if (e.actionMasked == MotionEvent.ACTION_UP) {
            val button = Native.panelHit(shared, e.x, e.y)
            if (button >= 0) press(button)
        }
        return true
    }

    private companion object {
        /** the id of the words for a screen reader, past any button's */
        const val WORDS_ID = 100
        val shared by lazy { Native.panelNew() }
        const val DEMO = "English\u001fF0This\u001fF0is\u001fF0the\u001fF0dictation\u001fF0popup\u001fF0سلام\u001fF0دنیا"
    }
}
