package io.github.evilenor.dictagram

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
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
        reach = Native.panelDraw(
            shared, state, voice?.message ?: "", voice?.level ?: 0.4f, age, spokenFor.toInt(),
            voice?.paused ?: false, voice?.finishing ?: false, copiedAt != 0L && now - copiedAt < 1200,
            voice == null || moving, scale, width / scale, if (wide) 1f else 3f,
            target, into.uppercase(java.util.Locale.ROOT), translated, image,
        )
        canvas.drawBitmap(image, 0f, 0f, null)
        if (voice != null && isShown) postInvalidateDelayed(if (age < 0.4f) 16 else 33)
    }

    @Suppress("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        // a touch beside the buttons, low down, belongs to the toolbar under the popup
        if (e.actionMasked == MotionEvent.ACTION_DOWN) {
            return e.y < height - overlap || Native.panelHit(shared, e.x, e.y) >= 0
        }
        if (e.actionMasked == MotionEvent.ACTION_UP) {
            val button = Native.panelHit(shared, e.x, e.y)
            if (button >= 0) {
                if (button == 3) copiedAt = SystemClock.uptimeMillis()
                hit(button)
                invalidate()
            }
        }
        return true
    }

    private companion object {
        val shared by lazy { Native.panelNew() }
        const val DEMO = "English\u001fF0This\u001fF0is\u001fF0the\u001fF0dictation\u001fF0popup\u001fF0سلام\u001fF0دنیا"
    }
}
