package io.github.evilenor.dictagram

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Typeface
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.StateListDrawable
import android.text.TextUtils
import android.util.LruCache
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams
import android.widget.BaseAdapter
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.TextView
import java.util.concurrent.Executors
import kotlin.math.abs
import kotlin.math.max

/**
 * The clipboard history, in the keys' place: two tiles to a row. A tap pastes, the pin keeps a copy, a swipe
 * to the side removes it and can be taken back.
 */
class ClipView(
    context: Context,
    private val paste: (Clip) -> Unit,
    private val back: () -> Unit,
    private val edit: () -> Unit,
) : LinearLayout(context) {

    private val dp = resources.displayMetrics.density
    private val icons = Icons()
    private var theme = Theme(context)
    private var clips: List<Clip> = emptyList()
    private val rows = Rows()
    /** only the rows on the screen are made, however many copies are pinned */
    private val list = ListView(context)
    private val body = FrameLayout(context)
    private val empty = TextView(context)
    private val undo = TextView(context)
    private var removed: Clip? = null
    private val forget = Runnable {
        removed = null
        undo.visibility = View.GONE
    }

    init {
        orientation = VERTICAL
        list.adapter = rows
        list.divider = null
        list.setSelector(ColorDrawable(0))
        list.cacheColorHint = 0
        list.setPadding(0, px(1), 0, px(1))
        body.addView(list, FrameLayout.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
        body.addView(empty, FrameLayout.LayoutParams(LayoutParams.MATCH_PARENT, px(140)))
    }

    /** the pin of a tile, filled when the copy is kept */
    private inner class Pin(private val on: Boolean, private val idle: Int) : View(context) {
        override fun onDraw(canvas: Canvas) = icons.draw(canvas, "pin", width / 2f, height / 2f, 18 * dp,
            if (on) theme.accent else idle, on)
    }

    private fun px(value: Int) = (value * dp).toInt()

    /** a pinned tile is told apart by its rim as well as by its pin */
    private fun face(color: Int, pinned: Boolean) = GradientDrawable().apply {
        setColor(color)
        cornerRadius = 12 * dp
        if (pinned) setStroke(max(1, px(1)), theme.faint)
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
        val leave = word("\u2039", theme.text) { back() }
        leave.textSize = 28f
        leave.includeFontPadding = false
        leave.contentDescription = Tongue.tr("Back to the keys")
        head.addView(leave, LayoutParams(px(52), LayoutParams.MATCH_PARENT))
        val title = word(Tongue.tr("Clipboard"), theme.text, null)
        title.textSize = 17f
        title.typeface = Typeface.DEFAULT_BOLD
        title.gravity = Gravity.CENTER_VERTICAL
        head.addView(title, LayoutParams(0, LayoutParams.MATCH_PARENT, 1f))
        // adding by hand, shortcuts and the order are set in the app, where there is room to type
        val change = word(Tongue.tr("Edit"), theme.accent) { edit() }
        change.contentDescription = Tongue.tr("Add or change pinned texts")
        head.addView(change, LayoutParams(px(56), LayoutParams.MATCH_PARENT))
        head.addView(word(Tongue.tr("Clear"), theme.accent) {
            Clips.clear(context)
            forget.run()
            fill()
        }, LayoutParams(px(64), LayoutParams.MATCH_PARENT))
        addView(head, LayoutParams.MATCH_PARENT, px(42))
        empty.text = Tongue.tr("Text and pictures you copy show up here.") + "\n" +
            Tongue.tr("Pin a copy to keep it, swipe it aside to remove it.")
        empty.textSize = 15f
        empty.gravity = Gravity.CENTER
        empty.setPadding(px(24), 0, px(24), 0)
        empty.setTextColor(theme.faint)
        addView(body, LayoutParams(LayoutParams.MATCH_PARENT, 0, 1f))
        undo.apply {
            text = Tongue.tr("Deleted. Tap to undo.")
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
        list.setSelection(0)
    }

    fun refresh() = fill()

    private fun fill() {
        clips = Clips.all(context)
        empty.visibility = if (clips.isEmpty()) View.VISIBLE else View.GONE
        rows.notifyDataSetChanged()
    }

    private inner class Rows : BaseAdapter() {
        override fun getCount() = (clips.size + 1) / 2
        override fun getItem(position: Int): Any = clips[position * 2]
        override fun getItemId(position: Int) = position.toLong()
        // the tiles take their own touches: a row is nothing to press
        override fun areAllItemsEnabled() = false
        override fun isEnabled(position: Int) = false

        override fun getView(position: Int, old: View?, parent: ViewGroup): View {
            val row = old as? LinearLayout ?: LinearLayout(context).apply { setPadding(px(5), px(4), px(5), px(4)) }
            row.removeAllViews()
            // a large font gets a taller tile, so that its three lines still fit
            val high = (px(TILE) * max(1f, resources.configuration.fontScale)).toInt()
            for (side in 0..1) {
                val at = LinearLayout.LayoutParams(0, high, 1f)
                at.setMargins(if (side == 0) 0 else px(4), 0, if (side == 0) px(4) else 0, 0)
                val clip = clips.getOrNull(position * 2 + side)
                // an empty place keeps the last tile of an odd count at its own width
                row.addView(if (clip == null) View(context) else tile(clip), at)
            }
            return row
        }
    }

    private fun tile(clip: Clip): View {
        val pin = Pin(clip.pinned, if (clip.pic) -1 else theme.faint)
        pin.contentDescription = Tongue.tr(if (clip.pinned) "Unpin" else "Pin")
        pin.setOnClickListener {
            Clips.pin(context, clip)
            fill()
        }
        val tile: ViewGroup = if (clip.pic) {
            // the picture fills its tile, the pin lies on it in a dark drop so that it shows on any picture
            pin.background = GradientDrawable().apply {
                setColor(0x99000000.toInt())
                cornerRadius = 15 * dp
            }
            FrameLayout(context).apply {
                addView(picture(clip),
                    FrameLayout.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
                addView(pin, FrameLayout.LayoutParams(px(42), px(30), Gravity.BOTTOM or Gravity.RIGHT))
            }
        } else LinearLayout(context).apply {
            orientation = VERTICAL
            val words = TextView(context)
            // a tile shows three lines: there is no need to lay out a whole long copy
            words.text = clip.text.trim().take(160)
            words.textSize = 14.5f
            words.maxLines = 3
            words.ellipsize = TextUtils.TruncateAt.END
            words.setTextColor(theme.text)
            // Persian starts from the right, English from the left
            words.textDirection = View.TEXT_DIRECTION_FIRST_STRONG
            words.textAlignment = View.TEXT_ALIGNMENT_TEXT_START
            words.setPadding(px(11), px(8), px(11), 0)
            addView(words, LinearLayout.LayoutParams(LayoutParams.MATCH_PARENT, 0, 1f))
            val at = LinearLayout.LayoutParams(px(42), px(30))
            at.gravity = Gravity.RIGHT
            addView(pin, at)
        }
        tile.background = StateListDrawable().apply {
            addState(intArrayOf(android.R.attr.state_pressed), face(theme.pressed, clip.pinned))
            addState(intArrayOf(), face(theme.key, clip.pinned))
        }
        // a picture keeps the tile's round corners
        tile.clipToOutline = true
        tile.setOnClickListener { paste(clip) }
        swipe(tile, clip)
        return tile
    }

    /** a small copy of the picture, read off the main thread so the panel opens at once */
    private fun picture(clip: Clip) = ImageView(context).apply {
        contentDescription = Tongue.tr("Picture")
        scaleType = ImageView.ScaleType.CENTER_CROP
        val kept = thumbs.get(clip.text)
        if (kept != null) {
            setImageBitmap(kept)
            return@apply
        }
        val file = Pics.file(context, clip.text) ?: return@apply
        val side = px(196)
        // one at a time: many pinned pictures must not all be decoded at once on a weak phone
        loader.execute {
            val small = Pics.thumb(file, side) ?: return@execute
            thumbs.put(clip.text, small)
            post { setImageBitmap(small) }
        }
    }

    private companion object {
        /** a tile's height, dp */
        const val TILE = 116
        val loader = Executors.newSingleThreadExecutor()
        val thumbs = LruCache<String, Bitmap>(8)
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

    /** A tap clicks; a finger going sideways takes the tile with it, and far enough removes it. */
    @SuppressLint("ClickableViewAccessibility")
    private fun swipe(tile: View, clip: Clip) {
        val slop = ViewConfiguration.get(context).scaledTouchSlop
        var x = 0f
        var y = 0f
        var swiping = false
        var moved = false
        tile.setOnTouchListener { view, e ->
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
