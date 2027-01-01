package io.github.evilenor.dictagram

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.WindowInsets
import android.widget.FrameLayout
import kotlin.math.hypot
import kotlin.math.roundToInt

/** How a floating keyboard is sized and placed. No Android code, so CI can unit test it. */
internal object Floating {
    /** the sheet's width on a screen [width] x [height] px: narrow enough to move, never wider than a hand needs */
    fun wide(width: Int, height: Int, dp: Float): Int =
        (if (width > height) minOf(width * 0.55f, 420 * dp) else minOf(width * 0.84f, 360 * dp)).roundToInt()

    /** [value] kept between [low] and [high]; [low] when there is no room at all */
    fun held(value: Int, low: Int, high: Int): Int = maxOf(low, minOf(value, high))
}

/**
 * Where the keyboard stands. Docked it is an ordinary keyboard along the bottom. Floating, the window covers the
 * screen, the app keeps its full height, and the sheet (the popup and the keys) is placed where it was dragged.
 */
class Ground(context: Context, private val sheet: View) : FrameLayout(context) {
    private val dp = resources.displayMetrics.density
    var afloat = false
        set(on) {
            if (field == on) return
            field = on
            load()
            requestLayout()
        }
    /** a finger is moving the sheet */
    var dragging = false
        private set
    /** the sheet's place: across as a share of the free width, and up from the bottom in dp */
    private var across = 0.5f
    private var up = 24f
    /** what the system bars take at the top and the bottom of the window */
    private var roof = 0
    private var floor = 0

    init {
        clipChildren = false
        clipToPadding = false
    }

    private fun load() {
        val prefs = Models.prefs(context)
        across = prefs.getFloat("floatAcross", 0.5f)
        up = prefs.getFloat("floatUp", 24f)
    }

    private fun highest() = maxOf(floor, height - roof - sheet.measuredHeight)

    fun drag(dx: Float, dy: Float) {
        if (!afloat) return
        dragging = true
        val free = maxOf(0, width - sheet.measuredWidth)
        if (free > 0) across = ((across * free + dx) / free).coerceIn(0f, 1f)
        // from where it is shown, which the room on screen may have held below where it was put
        val shown = Floating.held((up * dp).roundToInt(), floor, highest())
        up = Floating.held((shown - dy).roundToInt(), floor, highest()) / dp
        requestLayout()
    }

    fun keep() {
        dragging = false
        Models.prefs(context).edit().putFloat("floatAcross", across).putFloat("floatUp", up).apply()
        requestLayout()
    }

    @Suppress("DEPRECATION")
    override fun onApplyWindowInsets(insets: WindowInsets): WindowInsets {
        roof = insets.systemWindowInsetTop
        floor = insets.systemWindowInsetBottom
        if (afloat) requestLayout()
        return super.onApplyWindowInsets(insets)
    }

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        if (!afloat) return super.onMeasure(widthSpec, heightSpec)
        val width = MeasureSpec.getSize(widthSpec)
        val height = MeasureSpec.getSize(heightSpec)
        sheet.measure(MeasureSpec.makeMeasureSpec(Floating.wide(width, height, dp), MeasureSpec.EXACTLY),
            MeasureSpec.makeMeasureSpec(height, MeasureSpec.AT_MOST))
        setMeasuredDimension(width, height)
    }

    override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
        if (!afloat) return super.onLayout(changed, left, top, right, bottom)
        val wide = sheet.measuredWidth
        val tall = sheet.measuredHeight
        val x = (across * maxOf(0, width - wide)).roundToInt()
        val lift = Floating.held((up * dp).roundToInt(), floor, highest())
        sheet.layout(x, height - lift - tall, x + wide, height - lift)
    }
}

/** The handle under a floating keyboard: dragging it moves the keyboard, the sign at its end docks it again. */
class Grip(context: Context, private val ground: () -> Ground?, private val dock: () -> Unit) : View(context) {
    private val dp = resources.displayMetrics.density
    private val slop = ViewConfiguration.get(context).scaledTouchSlop
    private val icons = Icons()
    private val pen = Paint(Paint.ANTI_ALIAS_FLAG)
    var ink = 0
        set(color) { field = color; invalidate() }
    private var fromX = 0f
    private var fromY = 0f
    private var lastX = 0f
    private var lastY = 0f
    private var moved = false

    init {
        // a screen reader has no use for moving the keyboard about, only for putting it back
        contentDescription = "Full width keyboard"
        isClickable = true
    }

    override fun onMeasure(widthSpec: Int, heightSpec: Int) =
        setMeasuredDimension(MeasureSpec.getSize(widthSpec), (32 * dp).roundToInt())

    override fun onDraw(c: Canvas) {
        pen.color = ink
        pen.alpha = if (moved) 180 else 90
        val mid = height / 2f
        c.drawRoundRect(width / 2f - 22 * dp, mid - 2 * dp, width / 2f + 22 * dp, mid + 2 * dp, 2 * dp, 2 * dp, pen)
        icons.draw(c, "expand", width - 26 * dp, mid, 18 * dp, ink)
    }

    override fun onTouchEvent(e: MotionEvent): Boolean {
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                fromX = e.rawX
                fromY = e.rawY
                lastX = e.rawX
                lastY = e.rawY
                moved = false
            }
            MotionEvent.ACTION_MOVE -> {
                if (!moved && hypot(e.rawX - fromX, e.rawY - fromY) < slop) return true
                moved = true
                // on the screen's own scale: the handle travels with what it moves
                ground()?.drag(e.rawX - lastX, e.rawY - lastY)
                lastX = e.rawX
                lastY = e.rawY
                invalidate()
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                if (moved) ground()?.keep()
                else if (e.actionMasked == MotionEvent.ACTION_UP && e.x > width - 56 * dp) performClick()
                moved = false
                invalidate()
            }
        }
        return true
    }

    override fun performClick(): Boolean {
        super.performClick()
        dock()
        return true
    }
}
