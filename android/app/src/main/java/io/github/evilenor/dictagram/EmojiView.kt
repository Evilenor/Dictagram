package io.github.evilenor.dictagram

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.util.Log
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams
import android.widget.AbsListView
import android.widget.BaseAdapter
import android.widget.FrameLayout
import android.widget.GridView
import android.widget.LinearLayout
import android.widget.PopupWindow
import android.widget.TextView
import kotlin.math.abs

/** The five skin tones, for the hands and people Unicode gives them to. */
internal object Tones {
    private val range = 0x1F3FB..0x1F3FF
    /** an emoji without what asks for its colour -> as Unicode writes it; learned from the emoji list */
    private var toned = emptyMap<String, String>()

    fun learn(faces: List<String>) {
        toned = faces.associateBy { bare(it) }
    }

    private fun bare(face: String) = face.replace("\uFE0F", "")
    private fun first(face: String) = Character.charCount(face.codePointAt(0))

    /** [face] without its tone: what tone 0 shows, and what a choice is filed under. */
    fun base(face: String): String {
        if (face.isEmpty()) return face
        // a tone stands right after the first sign, in a person doing something too
        val at = first(face)
        val plain = if (face.length > at && face.codePointAt(at) in range) face.removeRange(at, at + 2) else face
        return toned[bare(plain)] ?: plain
    }

    fun takes(face: String) = bare(base(face)) in toned

    /** [face] in tone 1 to 5; 0 is the plain one, and what takes no tone stays as it is. */
    fun of(face: String, tone: Int): String {
        val plain = base(face)
        if (tone !in 1..5 || !takes(face)) return plain
        val at = first(plain)
        return plain.substring(0, at) + String(Character.toChars(range.first + tone - 1)) +
            plain.substring(at).removePrefix("\uFE0F")
    }
}

/** A small drawn icon that takes taps like a button. */
@SuppressLint("ViewConstructor")
internal class Glyph(
    context: Context,
    private val icons: Icons,
    private val name: String,
    private val color: Int,
    private val size: Float,
) : View(context) {
    override fun onDraw(canvas: Canvas) =
        icons.draw(canvas, name, width / 2f, height / 2f, size * resources.displayMetrics.density, color)
}

/**
 * The emoji panel, in the keys' place: recent ones first, then Unicode's kinds, a tap or a swipe apart;
 * search, letters, space and delete underneath.
 */
@SuppressLint("ViewConstructor", "ClickableViewAccessibility")
class EmojiView(
    context: Context,
    private val send: (Act, String) -> Unit,
    private val back: () -> Unit,
    private val find: () -> Unit,
    /** false in password and incognito fields: the pick is not kept in the recent ones */
    private val remember: () -> Boolean,
) : LinearLayout(context) {

    private val dp = resources.displayMetrics.density
    private val icons = Icons()
    private var theme = Theme(context)
    private var shown = emptyList<String>()
    private var chosen = 0
    private val tabs = LinearLayout(context)
    private val grid = GridView(context)
    private val empty = TextView(context)
    private val body = FrameLayout(context)
    private var offer: PopupWindow? = null
    /** each kind's emoji that this phone can draw, worked out once */
    private val kinds = HashMap<Int, List<String>>()

    /** as many columns as the panel is wide: a floating keyboard is narrower than the screen */
    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        val across = MeasureSpec.getSize(widthSpec)
        if (across > 0) grid.numColumns = maxOf(6, (across / (46 * dp)).toInt())
        super.onMeasure(widthSpec, heightSpec)
    }
    private var downX = 0f
    private var downY = 0f
    private var paging = false

    private val signs = listOf("clock" to "Recent", "emoji" to "Smileys", "person" to "People",
        "paw" to "Animals and nature", "cup" to "Food and drink", "car" to "Travel and places",
        "trophy" to "Activities", "bulb" to "Objects", "signs" to "Symbols", "flag" to "Flags")

    init {
        orientation = VERTICAL
        grid.selector = ColorDrawable(0)
        grid.adapter = object : BaseAdapter() {
            override fun getCount() = shown.size
            override fun getItem(i: Int) = shown[i]
            override fun getItemId(i: Int) = i.toLong()
            override fun getView(i: Int, old: View?, parent: ViewGroup): View {
                val view = old as? TextView ?: TextView(context).apply {
                    textSize = 28f
                    gravity = Gravity.CENTER
                    height = px(48)
                }
                view.setTextColor(theme.text)
                view.text = shown[i]
                return view
            }
        }
        grid.setOnItemClickListener { _, view, i, _ -> bounce(view); pick(shown[i]) }
        grid.setOnItemLongClickListener { _, view, i, _ -> offerTones(view, shown[i]) }
        grid.setOnScrollListener(object : AbsListView.OnScrollListener {
            override fun onScrollStateChanged(view: AbsListView?, state: Int) {
                if (state != AbsListView.OnScrollListener.SCROLL_STATE_IDLE) closeTones()
            }

            override fun onScroll(view: AbsListView?, first: Int, visible: Int, total: Int) {}
        })
        grid.setOnTouchListener { _, e -> turn(e) }
        empty.text = Tongue.tr("Emoji you use show up here.")
        empty.textSize = 14f
        empty.gravity = Gravity.CENTER
        body.addView(grid, FrameLayout.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
        body.addView(empty, FrameLayout.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
        grid.emptyView = empty
        // and it can be swiped away from, like the grid
        empty.setOnTouchListener { _, e -> turn(e); true }
    }

    private fun px(value: Int) = (value * dp).toInt()

    /** A finger drawn well to the side goes to the next or the previous kind. */
    private fun turn(e: MotionEvent): Boolean {
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                downX = e.x
                downY = e.y
                paging = false
            }
            MotionEvent.ACTION_MOVE -> {
                val across = e.x - downX
                if (!paging && abs(across) > 48 * dp && abs(across) > 2 * abs(e.y - downY)) {
                    paging = true
                    // the emoji under the finger is not picked after all
                    val cancel = MotionEvent.obtain(e)
                    cancel.action = MotionEvent.ACTION_CANCEL
                    grid.onTouchEvent(cancel)
                    cancel.recycle()
                    val way = if (across < 0) 1 else -1
                    val next = (chosen + way).coerceIn(0, signs.size - 1)
                    if (next != chosen) select(next, way)
                }
            }
        }
        return paging
    }

    /** One kind's sign in the top row, drawn in the keyboard's own lines; the chosen one sits on a soft disc. */
    private inner class Tab(private val kind: Int) : View(context) {
        private val mark = Paint(Paint.ANTI_ALIAS_FLAG)

        override fun onDraw(canvas: Canvas) {
            if (kind == chosen) {
                mark.color = if (theme.dark) theme.key else theme.special
                canvas.drawCircle(width / 2f, height / 2f, minOf(width, height) / 2f - 3 * dp, mark)
            }
            icons.weight = 1.6f
            icons.draw(canvas, signs[kind].first, width / 2f, height / 2f, 19 * dp, theme.text)
            icons.weight = Icons.WEIGHT
        }
    }

    private fun face(color: Int) = GradientDrawable().apply {
        setColor(color)
        cornerRadius = 9 * dp
    }

    /** Called each time the panel opens. */
    fun open(letters: String) {
        theme = Theme(context)
        setBackgroundColor(theme.back)
        empty.setTextColor(theme.faint)
        removeAllViews()
        tabs.removeAllViews()
        tabs.setBackgroundColor(theme.bar)
        signs.forEachIndexed { i, (_, name) ->
            val tab = Tab(i)
            tab.contentDescription = name
            tab.setOnClickListener { select(i, if (i > chosen) 1 else -1) }
            tabs.addView(tab, LayoutParams(0, LayoutParams.MATCH_PARENT, 1f))
        }
        addView(tabs, LayoutParams.MATCH_PARENT, px(42))
        addView(body, LayoutParams(LayoutParams.MATCH_PARENT, 0, 1f))
        addView(bottom(letters), LayoutParams.MATCH_PARENT, px(48))
        
        select(if (Emojis.recent(context).isEmpty()) 1 else 0, 0)
    }

    private fun bottom(letters: String): View {
        val row = LinearLayout(context)
        row.setPadding(px(3), px(3), px(3), px(4))
        fun add(view: View, weight: Float, color: Int) {
            view.background = face(color)
            row.addView(view, LayoutParams(0, LayoutParams.MATCH_PARENT, weight).apply { setMargins(px(3), 0, px(3), 0) })
        }
        fun word(text: String, size: Float, color: Int) = TextView(context).apply {
            this.text = text
            textSize = size
            gravity = Gravity.CENTER
            setTextColor(color)
        }
        val keys = word(letters, 15f, theme.text)
        keys.setOnClickListener { back() }
        add(keys, 1.4f, theme.special)

        val search = LinearLayout(context)
        search.gravity = Gravity.CENTER
        search.addView(Glyph(context, icons, "search", theme.faint, 17f), px(24), px(24))
        search.addView(word(Tongue.tr("Search"), 14f, theme.faint))
        search.contentDescription = Tongue.tr("Search emoji")
        search.setOnClickListener { find() }
        add(search, 2.4f, theme.key)
        // where it stands, once it has settled: the smoke test taps there
        search.postDelayed({
            val at = IntArray(2)
            search.getLocationOnScreen(at)
            Log.i("Dictagram", "emoji search key at ${at[0] + search.width / 2} ${at[1] + search.height / 2}")
        }, 400)

        val space = word("␣", 18f, theme.faint)
        space.contentDescription = Tongue.tr("Space")
        space.setOnClickListener { send(Act.SPACE, "") }
        add(space, 2.6f, theme.key)

        val delete = Glyph(context, icons, "delete", theme.text, 22f)
        delete.contentDescription = Tongue.tr("Delete")
        val again = object : Runnable {
            override fun run() {
                send(Act.DELETE, "")
                delete.postDelayed(this, 60)
            }
        }
        delete.setOnTouchListener { view, e ->
            if (e.actionMasked == MotionEvent.ACTION_DOWN) {
                send(Act.DELETE, "")
                view.postDelayed(again, 400)
            } else if (e.actionMasked == MotionEvent.ACTION_UP || e.actionMasked == MotionEvent.ACTION_CANCEL) {
                view.removeCallbacks(again)
            }
            true
        }
        add(delete, 1.4f, theme.special)
        return row
    }

    /** [way] is the side the new kind comes in from: 1 the right, -1 the left, 0 none. */
    private fun select(kind: Int, way: Int) {
        closeTones()
        chosen = kind
        fill()
        for (i in 0 until tabs.childCount) {
            val tab = tabs.getChildAt(i)
            tab.alpha = if (i == chosen) 1f else 0.45f
            tab.invalidate()
        }
        grid.setSelection(0)
        grid.animate().cancel()
        val move = way != 0 && Motion.on(context)
        grid.translationX = if (move) way * 24 * dp else 0f
        grid.alpha = if (move) 0.3f else 1f
        if (move) grid.animate().translationX(0f).alpha(1f).setDuration(160).start()
    }

    /** The chosen kind's emoji, each in the tone last picked for it. */
    private fun fill() {
        shown = if (chosen == 0) Emojis.drawn(Emojis.recent(context))
        else Emojis.toned(context, kinds.getOrPut(chosen) {
            Emojis.drawn(Emojis.groups(context).getOrElse(chosen - 1) { emptyList() })
        })
        (grid.adapter as BaseAdapter).notifyDataSetChanged()
    }

    /** A held hand or person offers its tones above it; the one picked stays that emoji's from then on. */
    private fun offerTones(over: View, face: String): Boolean {
        // Android 6 and older draw a tone as a square of its own, so nothing is offered there
        if (Build.VERSION.SDK_INT < 24 || !Tones.takes(face)) return false
        val faces = Emojis.drawn((0..5).map { Tones.of(face, it) })
        if (faces.size < 2) return false
        closeTones()
        val cell = px(44)
        val pad = px(4)
        val row = LinearLayout(context)
        row.setPadding(pad, pad, pad, pad)
        row.background = GradientDrawable().apply {
            setColor(theme.bubble)
            cornerRadius = 16 * dp
            setStroke(maxOf(1, dp.toInt()), theme.pressed)
        }
        for (one in faces) {
            val view = TextView(context)
            view.text = one
            view.textSize = 28f
            view.gravity = Gravity.CENTER
            view.setTextColor(theme.text)
            view.setOnClickListener {
                closeTones()
                if (remember()) Emojis.keepTone(context, one)
                pick(one)
                // the recent ones keep their places under the finger
                if (chosen != 0) fill()
            }
            row.addView(view, LayoutParams(cell, cell))
        }
        val wide = faces.size * cell + 2 * pad
        val tall = cell + 2 * pad
        val at = IntArray(2).also { over.getLocationInWindow(it) }
        val mine = IntArray(2).also { getLocationInWindow(it) }
        val from = at[0] - mine[0]
        // centred on the held emoji, kept inside the panel
        val left = (from + (over.width - wide) / 2).coerceIn(0, maxOf(0, width - wide))
        offer = PopupWindow(row, wide, tall).apply {
            isClippingEnabled = false
            isOutsideTouchable = true
            setBackgroundDrawable(ColorDrawable(0))
            showAsDropDown(over, left - from, -over.height - tall)
        }
        Log.i("Dictagram", "tones offered: ${faces.size}")
        return true
    }

    private fun closeTones() {
        offer?.dismiss()
        offer = null
    }

    override fun onVisibilityChanged(changedView: View, visibility: Int) {
        super.onVisibilityChanged(changedView, visibility)
        if (visibility != View.VISIBLE) closeTones()
    }

    override fun onWindowVisibilityChanged(visibility: Int) {
        super.onWindowVisibilityChanged(visibility)
        if (visibility != View.VISIBLE) closeTones()
    }

    override fun onDetachedFromWindow() {
        closeTones()
        super.onDetachedFromWindow()
    }

    /** The picked face jumps. */
    private fun bounce(view: View) {
        if (!Motion.on(context)) return
        view.animate().scaleX(1.45f).scaleY(1.45f).setDuration(80).withEndAction {
            view.animate().scaleX(1f).scaleY(1f).setDuration(140).start()
        }.start()
    }

    private fun pick(emoji: String) {
        send(Act.TEXT, emoji)
        if (remember()) Emojis.keep(context, emoji)
    }
}
