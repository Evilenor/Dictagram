package io.github.evilenor.dictagram

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.drawable.GradientDrawable
import android.os.SystemClock
import android.transition.ChangeBounds
import android.transition.Fade
import android.transition.TransitionManager
import android.transition.TransitionSet
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.animation.DecelerateInterpolator
import android.widget.LinearLayout
import android.widget.TextView

// The moving pieces of the settings pages: rows that share a surface, the sliding choice, the button that
// says its name.

/** Rows that belong together share one surface, parted by hairlines that start where the words do. */
class Group(context: Context) : LinearLayout(context) {
    private val dp = resources.displayMetrics.density
    private val paint = Paint().apply { color = Palette.SEPARATOR }

    init {
        orientation = VERTICAL
        setWillNotDraw(false)
        background = GradientDrawable().apply {
            setColor(Palette.CARD)
            cornerRadius = 26 * dp
            setStroke(maxOf(1, dp.toInt()), Palette.EDGE)
        }
        // a row's ripple and tint stop at the rounded corners
        clipToOutline = true
    }

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        super.onMeasure(widthSpec, heightSpec)
        // every row put away (by a search): no empty strip stays behind
        if ((0 until childCount).all { getChildAt(it).visibility == GONE }) setMeasuredDimension(measuredWidth, 0)
    }

    /** A row's tag says where its hairline starts, in dp. */
    override fun dispatchDraw(canvas: Canvas) {
        super.dispatchDraw(canvas)
        var above = false
        for (i in 0 until childCount) {
            val row = getChildAt(i)
            if (row.visibility == GONE) continue
            if (above) {
                val inset = (row.tag as? Int ?: 14) * dp
                val rtl = layoutDirection == LAYOUT_DIRECTION_RTL
                canvas.drawRect(if (rtl) 0f else inset, row.top.toFloat(), if (rtl) width - inset else width.toFloat(),
                    row.top + maxOf(1f, 0.7f * dp), paint)
            }
            above = true
        }
    }
}

/** One of a few, side by side on one track; the lit part slides to the one tapped. */
@SuppressLint("ViewConstructor")
class Segments(ui: Ui, names: List<String>, start: Int, from: Int, tapped: (Int) -> Unit) : LinearLayout(ui.context) {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val box = RectF()
    private val round = ui.dp(19).toFloat()
    private val motion = Motion.on(ui.context)
    private var chosen = start
    private var before = if (from >= 0 && from < names.size) from else start
    private var since = if (before != start) SystemClock.uptimeMillis() else 0L

    init {
        setWillNotDraw(false)
        background = ui.shape(Palette.TRACK, 22, Palette.EDGE)
        setPadding(ui.dp(3), ui.dp(3), ui.dp(3), ui.dp(3))
        names.forEachIndexed { i, name ->
            val word = ui.label(name, 13f, Palette.TEXT, true).apply {
                gravity = Gravity.CENTER
                // a long name or a large system font takes a second line instead of being cut
                maxLines = 2
                minHeight = ui.dp(38)
                setPadding(ui.dp(6), ui.dp(3), ui.dp(6), ui.dp(3))
                background = ui.ripple(ui.shape(0, 19), 19)
                isFocusable = true
                setOnClickListener {
                    choose(i)
                    tapped(i)
                }
            }
            // each takes its word's width and an equal share of what is left
            addView(word, LayoutParams(-2, -1, 1f))
        }
        words()
    }

    fun choose(at: Int) {
        if (at == chosen) return
        before = chosen
        chosen = at
        since = SystemClock.uptimeMillis()
        words()
        invalidate()
    }

    private fun words() {
        for (i in 0 until childCount) {
            val word = getChildAt(i) as TextView
            word.setTextColor(if (i == chosen) -1 else Palette.GREY)
            word.isSelected = i == chosen
        }
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        paint.shader = LinearGradient(0f, 0f, 0f, h.toFloat(), Palette.BLUE_TOP, Palette.BLUE_LOW, Shader.TileMode.CLAMP)
    }

    override fun onDraw(canvas: Canvas) {
        val to = getChildAt(chosen) ?: return
        val old = getChildAt(before) ?: to
        val t = if (motion) Motion.out((SystemClock.uptimeMillis() - since) / 220f) else 1f
        box.set(old.left + (to.left - old.left) * t, to.top.toFloat(),
            old.right + (to.right - old.right) * t, to.bottom.toFloat())
        canvas.drawRoundRect(box, round, round, paint)
        if (t < 1f) postInvalidateOnAnimation()
    }
}

/**
 * A round button that is only its drawing. What it is called, or what it is about to do, opens out of it for a
 * moment: on a long press, or when a second tap is wanted.
 */
@SuppressLint("ViewConstructor")
class ActButton(
    private val ui: Ui, private val icon: String, private val name: String, private val tint: Int = Palette.TEXT,
    private val filled: Boolean = false, tapped: (ActButton) -> Unit,
) : LinearLayout(ui.context) {
    private val glyph = IconView(ui.context, icon, tint, 18, filled)
    private val mark = IconView(ui.context, "done", Palette.GREEN, 18)
    private val word = ui.label("", 13f, -1, true)
    private val shut = Runnable { rest() }
    /** true while it asks to be tapped once more */
    var armed = false
        private set

    init {
        gravity = Gravity.CENTER_VERTICAL
        contentDescription = Tongue.tr(name)
        isClickable = true
        isFocusable = true
        dress(Palette.CHIP)
        Motion.press(this, 0.9f)
        addView(glyph, LayoutParams(ui.dp(38), ui.dp(38)))
        addView(mark, LayoutParams(ui.dp(38), ui.dp(38)))
        mark.visibility = View.GONE
        word.maxLines = 1
        word.setPadding(0, 0, ui.dp(13), 0)
        word.visibility = View.GONE
        addView(word)
        setOnClickListener { tapped(this) }
        setOnLongClickListener {
            open(Tongue.tr(name), Palette.CHIP)
            true
        }
    }

    private fun dress(color: Int) {
        background = ui.ripple(ui.shape(color, 19), 19)
    }

    /** The row makes room smoothly instead of jumping. */
    private fun ease() {
        val row = parent as? ViewGroup ?: return
        if (Motion.on(context)) TransitionManager.beginDelayedTransition(row, TransitionSet()
            .addTransition(ChangeBounds()).addTransition(Fade(Fade.IN))
            .setDuration(200).setInterpolator(DecelerateInterpolator(1.6f)))
    }

    private fun open(value: String, color: Int) {
        removeCallbacks(shut)
        ease()
        word.text = value
        word.visibility = View.VISIBLE
        dress(color)
        announceForAccessibility(value)
        postDelayed(shut, 2200)
    }

    /** The first tap of something that cannot be undone: the button asks, and a second tap does it. */
    fun arm(question: String) {
        armed = true
        open(Tongue.tr(question), Palette.RED)
    }

    /** It was done: the drawing turns into a tick for a moment. */
    fun done() {
        removeCallbacks(shut)
        glyph.visibility = View.GONE
        mark.visibility = View.VISIBLE
        if (Motion.on(context)) {
            mark.scaleX = 0.4f
            mark.scaleY = 0.4f
            mark.animate().scaleX(1f).scaleY(1f).setDuration(220)
                .setInterpolator(android.view.animation.OvershootInterpolator(2.4f)).start()
        }
        postDelayed(shut, 1200)
    }

    private fun rest() {
        armed = false
        ease()
        word.visibility = View.GONE
        mark.visibility = View.GONE
        glyph.visibility = View.VISIBLE
        dress(Palette.CHIP)
    }
}
