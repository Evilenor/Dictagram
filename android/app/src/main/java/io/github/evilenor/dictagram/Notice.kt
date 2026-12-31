package io.github.evilenor.dictagram

import android.content.Context
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.util.Log
import android.view.Gravity
import android.view.View
import android.widget.LinearLayout
import android.widget.TextView

/**
 * What went wrong, or what just happened, said where the person is looking: a card over the toolbar with,
 * where something can be done about it, the button that does it. A toast can do neither.
 */
class Notice(context: Context, private val shown: (Boolean) -> Unit) : LinearLayout(context) {
    private val dp = resources.displayMetrics.density
    // the card stays inside the toolbar's strip, so the keys under it stay whole
    private val high = ((toolbarDp(context) - 4) * dp).toInt()
    private val dot = View(context)
    private val words = TextView(context)
    private val button = TextView(context)
    private var run: (() -> Unit)? = null
    private val leave = Runnable { hide() }

    init {
        gravity = Gravity.CENTER_VERTICAL
        visibility = GONE
        minimumHeight = high
        setPadding(px(14), 0, px(4), 0)
        words.textSize = 13f
        words.includeFontPadding = false
        words.maxLines = 2
        words.setPadding(px(10), 0, px(8), 0)
        words.accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        button.textSize = 14f
        button.typeface = Typeface.DEFAULT_BOLD
        button.gravity = Gravity.CENTER
        button.setPadding(px(14), 0, px(14), 0)
        button.setOnClickListener {
            val act = run
            hide()
            act?.invoke()
        }
        addView(dot, px(8), px(8))
        addView(words, LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f))
        addView(button, LayoutParams.WRAP_CONTENT, high)
        setOnClickListener { hide() }
    }

    private fun px(value: Int) = (value * dp).toInt()

    /** [bad] marks something that did not work; [label] names the button; [stay] is in ms. */
    fun show(text: String, bad: Boolean, label: String?, stay: Long, act: () -> Unit) {
        val theme = Theme(context)
        background = GradientDrawable().apply {
            setColor(theme.key)
            cornerRadius = 12 * dp
            setStroke(maxOf(1, px(1)), theme.pressed)
        }
        dot.background = GradientDrawable().apply {
            shape = GradientDrawable.OVAL
            setColor(if (bad) BAD else theme.accent)
        }
        words.text = text
        words.setTextColor(theme.text)
        button.text = label.orEmpty()
        button.setTextColor(theme.accent)
        button.visibility = if (label == null) GONE else VISIBLE
        run = if (label == null) null else act
        removeCallbacks(leave)
        val fresh = visibility != VISIBLE
        visibility = VISIBLE
        shown(true)
        if (fresh) Motion.enter(this, -10 * dp)
        // a button needs longer: it has to be read and reached
        postDelayed(leave, if (stay > 0) stay else if (label != null) 6000L else 3000L)
        // not the words: they may name what the person was doing
        Log.i("Dictagram", "notice: bad=$bad button=${label != null}")
    }

    fun hide() {
        removeCallbacks(leave)
        if (visibility == GONE) return
        visibility = GONE
        run = null
        shown(false)
    }

    private companion object {
        val BAD = 0xFFFF6B6B.toInt()
    }
}
