package io.github.evilenor.dictagram

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.drawable.Drawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.StateListDrawable
import android.text.TextUtils
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup.LayoutParams
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import java.util.concurrent.Executors
import kotlin.math.abs

/**
 * The clipboard history, in the keys' place: a tap pastes, the pin keeps a copy, a swipe to the side
 * removes it and can be taken back.
 */
class ClipView(
    context: Context,
    private val paste: (Clip) -> Unit,
    private val back: () -> Unit,
) : LinearLayout(context) {

    private val dp = resources.displayMetrics.density
    private val icons = Icons()
    private var theme = Theme(context)
    private val list = LinearLayout(context).apply { orientation = VERTICAL }
    private val scroll = ScrollView(context)
    private val undo = TextView(context)
    private var removed: Clip? = null
    private val forget = Runnable {
        removed = null
        undo.visibility = View.GONE
    }

    init {
        orientation = VERTICAL
        scroll.addView(list)
    }

    /** the pin at the end of a row, filled and blue when the copy is kept */
    private inner class Pin(private val on: Boolean) : View(context) {
        override fun onDraw(canvas: Canvas) = icons.draw(canvas, "pin", width / 2f, height / 2f, 20 * dp,
            if (on) theme.accent else theme.faint, on)
    }

    private fun px(value: Int) = (value * dp).toInt()

    private fun round(color: Int): Drawable = GradientDrawable().apply {
        setColor(color)
        cornerRadius = 10 * dp
    }

    private fun word(text: String, color: Int, act: (() -> Unit)?) = TextView(context).apply {
        this.text = text
        textSize = 15f
        gravity = Gravity.CENTER
        setTextColor(color)
        if (act != null) setOnClickListener { act() }
    }

    /** Called each time the panel opens. */
    fun open() {
        theme = Theme(context)
        setBackgroundColor(theme.back)
        removeAllViews()
        val head = LinearLayout(context)
        head.setBackgroundColor(theme.bar)
        head.addView(word("ABC", theme.text) { back() }, LayoutParams(px(64), LayoutParams.MATCH_PARENT))
        head.addView(word("Clipboard", theme.faint, null), LayoutParams(0, LayoutParams.MATCH_PARENT, 1f))
        head.addView(word("Clear", theme.accent) {
            Clips.clear(context)
            forget.run()
            fill()
        }, LayoutParams(px(64), LayoutParams.MATCH_PARENT))
        addView(head, LayoutParams.MATCH_PARENT, px(42))
        addView(scroll, LayoutParams(LayoutParams.MATCH_PARENT, 0, 1f))
        undo.apply {
            text = "Deleted. Tap to undo."
            textSize = 14f
            gravity = Gravity.CENTER
            setTextColor(theme.accent)
            setBackgroundColor(theme.bar)
            setOnClickListener {
                removed?.let { Clips.restore(context, it) }
                forget.run()
                fill()
            }
        }
        addView(undo, LayoutParams.MATCH_PARENT, px(40))
        removeCallbacks(forget)
        forget.run()
        fill()
        Clips.tidy(context)
        scroll.scrollTo(0, 0)
    }

    fun refresh() = fill()

    private fun fill() {
        list.removeAllViews()
        list.setPadding(px(6), px(3), px(6), px(3))
        val clips = Clips.all(context)
        if (clips.isEmpty()) {
            val empty = word("Text and pictures you copy show up here.\nPin a copy to keep it.", theme.faint, null)
            list.addView(empty, LayoutParams.MATCH_PARENT, px(120))
        }
        for (clip in clips) {
            val at = LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
            at.setMargins(0, px(3), 0, px(3))
            list.addView(row(clip), at)
        }
    }

    private fun row(clip: Clip): View {
        val row = LinearLayout(context)
        row.gravity = Gravity.CENTER_VERTICAL
        row.background = StateListDrawable().apply {
            addState(intArrayOf(android.R.attr.state_pressed), round(theme.pressed))
            addState(intArrayOf(), round(theme.key))
        }
        val text = TextView(context).apply {
            // a row shows two lines: there is no need to lay out a whole long copy
            text = clip.text.trim().take(200)
            textSize = 15f
            maxLines = 2
            ellipsize = TextUtils.TruncateAt.END
            setTextColor(theme.text)
            // Persian starts from the right, English from the left
            textDirection = View.TEXT_DIRECTION_FIRST_STRONG
            textAlignment = View.TEXT_ALIGNMENT_TEXT_START
            minHeight = px(48)
            gravity = Gravity.CENTER_VERTICAL
            setPadding(px(12), px(6), px(4), px(6))
        }
        row.addView(if (clip.pic) picture(clip) else text, LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f))
        val pin = Pin(clip.pinned)
        pin.contentDescription = if (clip.pinned) "Unpin" else "Pin"
        pin.setOnClickListener {
            Clips.pin(context, clip)
            fill()
        }
        row.addView(pin, px(46), px(48))
        row.setOnClickListener { paste(clip) }
        swipe(row, clip)
        return row
    }

    /** a small copy of the picture, read off the main thread so the list opens at once */
    private fun picture(clip: Clip) = ImageView(context).apply {
        contentDescription = "Picture"
        scaleType = ImageView.ScaleType.FIT_START
        minimumHeight = px(84)
        maxHeight = px(84)
        adjustViewBounds = true
        setPadding(px(12), px(6), px(4), px(6))
        val file = Pics.file(context, clip.text) ?: return@apply
        val side = px(96)
        // one at a time: many pinned pictures must not all be decoded at once on a weak phone
        loader.execute {
            val small = Pics.thumb(file, side)
            post { setImageBitmap(small) }
        }
    }

    private companion object {
        val loader = Executors.newSingleThreadExecutor()
    }

    private fun remove(clip: Clip) {
        Clips.delete(context, clip)
        removed = clip
        undo.visibility = View.VISIBLE
        removeCallbacks(forget)
        postDelayed(forget, 4000)
        fill()
    }

    private fun settle(view: View) {
        if (Motion.on(context)) view.animate().translationX(0f).alpha(1f).setDuration(150).start()
        else {
            view.translationX = 0f
            view.alpha = 1f
        }
    }

    /** A tap clicks; a finger going sideways takes the row with it, and far enough removes it. */
    @SuppressLint("ClickableViewAccessibility")
    private fun swipe(row: View, clip: Clip) {
        val slop = ViewConfiguration.get(context).scaledTouchSlop
        var x = 0f
        var y = 0f
        var swiping = false
        var moved = false
        row.setOnTouchListener { view, e ->
            val across = e.rawX - x
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    x = e.rawX
                    y = e.rawY
                    swiping = false
                    moved = false
                    view.isPressed = true
                }
                MotionEvent.ACTION_MOVE -> {
                    if (abs(across) > slop || abs(e.rawY - y) > slop) {
                        moved = true
                        view.isPressed = false
                    }
                    if (!swiping && abs(across) > slop && abs(across) > abs(e.rawY - y)) {
                        swiping = true
                        // the list must not take the finger for a scroll
                        view.parent.requestDisallowInterceptTouchEvent(true)
                    }
                    if (swiping) {
                        view.translationX = across
                        view.alpha = 1f - (abs(across) / view.width).coerceAtMost(0.8f)
                    }
                }
                MotionEvent.ACTION_UP -> {
                    view.isPressed = false
                    if (swiping && abs(across) > view.width * 0.35f) remove(clip)
                    else if (swiping) settle(view)
                    else if (!moved) view.performClick()
                }
                MotionEvent.ACTION_CANCEL -> {
                    view.isPressed = false
                    settle(view)
                }
            }
            true
        }
    }
}
