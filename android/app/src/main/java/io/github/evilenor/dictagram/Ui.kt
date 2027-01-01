package io.github.evilenor.dictagram

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import android.graphics.drawable.Drawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.InsetDrawable
import android.graphics.drawable.RippleDrawable
import android.os.SystemClock
import android.text.Editable
import android.text.TextWatcher
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import kotlin.math.abs
import kotlin.math.sin

/** True black with lifted grey surfaces on it, and the blue of the desktop window. */
object Palette {
    const val WINDOW = 0xFF000000.toInt()
    const val CARD = 0xFF0C0C0F.toInt()
    const val EDGE = 0xFF22232B.toInt()
    const val CHIP = 0xFF202025.toInt()
    const val TRACK = 0xFF121216.toInt()
    const val SEPARATOR = 0xFF1C1D23.toInt()
    /** the blue light at the top of the window */
    const val GLOW = 0xFF0C1630.toInt()
    const val GREEN = 0xFF30C466.toInt()
    const val BLUE_TOP = 0xFF3B8BF4.toInt()
    const val BLUE_LOW = 0xFF254ECE.toInt()
    const val LINK = 0xFF419CFF.toInt()
    const val TEXT = 0xFFF4F5F8.toInt()
    const val GREY = 0xFF8E9099.toInt()
    /** behind "Delete?" once a delete is armed */
    const val RED = 0xFFE54E46.toInt()
}

class Card(val root: LinearLayout, val body: LinearLayout, val title: TextView, val hint: TextView)

/** The building blocks of the settings pages, after the desktop window: cards, chips, switches, tabs. */
class Ui(val context: Context) {
    private val density = context.resources.displayMetrics.density
    private val prefs get() = Models.prefs(context)

    fun dp(n: Int) = (n * density + 0.5f).toInt()

    fun shape(color: Int, radius: Int, edge: Int = 0) = GradientDrawable().apply {
        setColor(color)
        cornerRadius = dp(radius).toFloat()
        if (edge != 0) setStroke(dp(1), edge)
    }

    fun blue(radius: Int) = GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
        intArrayOf(Palette.BLUE_TOP, Palette.BLUE_LOW)).apply { cornerRadius = dp(radius).toFloat() }

    fun ripple(back: Drawable, radius: Int) =
        RippleDrawable(ColorStateList.valueOf(0x26FFFFFF), back, shape(-1, radius))

    /** A drawable put behind a view without taking its padding away: an inset drawable brings its own. */
    fun wear(view: View, back: Drawable) {
        val left = view.paddingLeft
        val right = view.paddingRight
        view.background = back
        view.setPadding(left, 0, right, 0)
    }

    /** What a pill button wears: drawn lower than it is tall, so it stays easy to hit without looking heavy. */
    fun pill(back: Drawable) = InsetDrawable(ripple(back, 17), 0, dp(3), 0, dp(3))

    /** The round mark a row is known by: one hue, so a page of rows stays calm. */
    fun tile(icon: String, side: Int = 36) = IconView(context, icon, 0xFF6FB2FF.toInt(), side / 2).apply {
        background = shape(0xFF121A2A.toInt(), side / 2)
    }

    fun label(value: CharSequence, size: Float, color: Int = Palette.TEXT, bold: Boolean = false) =
        TextView(context).apply {
            text = value
            textSize = size
            setTextColor(color)
            if (bold) typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
        }

    fun column() = LinearLayout(context).apply { orientation = LinearLayout.VERTICAL }
    fun line() = LinearLayout(context).apply { gravity = Gravity.CENTER_VERTICAL }

    fun add(into: LinearLayout, view: View, top: Int = 0) {
        into.addView(view, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(top) })
    }

    fun title(into: LinearLayout, value: String) {
        val words = Tongue.tr(value)
        add(into, label(words, 11.5f, Palette.GREY, true).apply {
            isAllCaps = true
            // spaced letters would break the joins of Persian writing
            letterSpacing = if (Tongue.joined) 0f else 0.12f
            contentDescription = words
            setPaddingRelative(dp(16), 0, 0, 0)
        }, 24)
    }

    fun note(into: LinearLayout, value: String) =
        add(into, label(Tongue.tr(value), 12.5f, Palette.GREY).apply { setPadding(dp(14), 0, dp(14), 0) }, 8)

    /** Ends a group of rows where no title or note does. */
    fun gap(into: LinearLayout) {
        into.addView(android.widget.Space(context), LinearLayout.LayoutParams(-1, dp(4)))
    }

    /**
     * A row: a colored icon, a title and a line under it; what the caller adds to its body goes below them.
     * Rows added one after another share a surface.
     */
    fun card(into: LinearLayout, icon: String?, title: String, hint: String = "", end: View? = null,
        click: (() -> Unit)? = null): Card {
        val root = line().apply {
            gravity = Gravity.TOP
            setPadding(dp(16), dp(14), dp(16), dp(14))
            if (click != null) {
                background = ripple(shape(0, 0), 0)
                isFocusable = true
                Motion.press(this, 0.98f)
                setOnClickListener { click() }
            }
        }
        if (icon != null) root.addView(tile(icon),
            LinearLayout.LayoutParams(dp(36), dp(36)).apply { marginEnd = dp(14) })
        val body = column()
        root.addView(body, LinearLayout.LayoutParams(0, -2, 1f))
        val head = line().apply { minimumHeight = dp(34) }
        val words = column()
        val name = label(Tongue.tr(title), 15f)
        val under = label(Tongue.tr(hint), 12.5f, Palette.GREY)
        // a name in Persian or Arabic keeps its letters' order but starts where the other rows start
        name.textAlignment = View.TEXT_ALIGNMENT_VIEW_START
        under.textAlignment = View.TEXT_ALIGNMENT_VIEW_START
        words.addView(name)
        words.addView(under)
        if (hint.isEmpty()) under.visibility = View.GONE
        head.addView(words, LinearLayout.LayoutParams(0, -2, 1f))
        if (end != null) head.addView(end, LinearLayout.LayoutParams(-2, -2).apply { marginStart = dp(10) })
        body.addView(head, -1, -2)
        val group = into.getChildAt(into.childCount - 1) as? Group ?: Group(context).also { add(into, it, 10) }
        root.tag = if (icon != null) 66 else 16
        group.addView(root, LinearLayout.LayoutParams(-1, -2))
        return Card(root, body, name, under)
    }

    /** which folded rows are open: kept while the window lives, so a redraw does not shut them */
    private val unfolded = HashSet<String>()

    /** A row that shows what it is about until tapped; the rest opens under it. What it gives back takes the rest. */
    fun fold(into: LinearLayout, icon: String, title: String, hint: String): LinearLayout {
        val inner = column().apply {
            // a tap on the text inside is not a tap on the row: it does not shut what is being read
            isClickable = true
            visibility = if (title in unfolded) View.VISIBLE else View.GONE
        }
        val chevron = IconView(context, "down", Palette.GREY, 13).apply { rotation = if (title in unfolded) 180f else 0f }
        val card = card(into, icon, title, hint, chevron) {
            val open = inner.visibility != View.VISIBLE
            if (open) unfolded.add(title) else unfolded.remove(title)
            inner.visibility = if (open) View.VISIBLE else View.GONE
            chevron.animate().rotation(if (open) 180f else 0f).setDuration(if (Motion.on(context)) 240L else 0L).start()
            if (open) Motion.enter(inner, -dp(8).toFloat())
        }
        // a bare view takes all the width offered unless told its size
        chevron.layoutParams = LinearLayout.LayoutParams(dp(20), dp(20)).apply { marginStart = dp(10) }
        card.body.addView(inner, -1, -2)
        return inner
    }

    fun chip(value: String, click: () -> Unit) = label(Tongue.tr(value), 13f, Palette.TEXT, true).apply {
        gravity = Gravity.CENTER
        minHeight = dp(40)
        minWidth = dp(56)
        background = pill(shape(Palette.CHIP, 17))
        setPadding(dp(14), 0, dp(14), 0)
        isClickable = true
        isFocusable = true
        Motion.press(this)
        setOnClickListener { click() }
    }

    /** A chip with a small drawing before its words. */
    fun iconChip(icon: String, value: String, click: () -> Unit) = line().apply {
        gravity = Gravity.CENTER
        minimumHeight = dp(40)
        background = pill(shape(Palette.CHIP, 17))
        setPadding(dp(12), 0, dp(14), 0)
        isClickable = true
        isFocusable = true
        addView(IconView(context, icon, Palette.TEXT, 15), LinearLayout.LayoutParams(dp(15), dp(15)))
        addView(label(Tongue.tr(value), 13f, Palette.TEXT, true), LinearLayout.LayoutParams(-2, -2).apply { marginStart = dp(7) })
        Motion.press(this)
        setOnClickListener { click() }
    }

    fun paint(chip: View, on: Boolean) {
        wear(chip, pill(if (on) blue(17) else shape(Palette.CHIP, 17)))
        chip.isSelected = on
    }

    /** where each sliding choice last stood, so that one rebuilt with its page still slides from there */
    private val stood = HashMap<String, Int>()

    private fun segments(names: List<String>, at: Int, key: String, tapped: (Int) -> Unit): Segments {
        val from = stood.put(key, at) ?: at
        return Segments(this, names.map(Tongue::tr), at, from) {
            tapped(it)
            // only now: a page redrawn by the tap has to find the old place still here
            stood[key] = it
        }
    }

    /** Choices of which one is chosen: a few short ones on a sliding track, a long or open list as pills. */
    fun chips(into: LinearLayout, options: List<Pair<String, String>>, current: () -> String,
        more: List<Pair<String, () -> Unit>> = emptyList(), key: String = "", pick: (String) -> Unit) {
        if (more.isEmpty() && options.size in 2..4 && options.sumOf { it.second.length } <= 36) {
            fun at() = options.indexOfFirst { it.first == current() }
            var track: Segments? = null
            track = segments(options.map { it.second }, at(), key + options.joinToString { it.first }) {
                pick(options[it].first)
                // a choice that was refused slides back
                track?.choose(at())
            }
            add(into, track, 10)
            return
        }
        val flow = Flow(context, dp(6))
        val all = ArrayList<Pair<String, View>>()
        fun repaint() = all.forEach { paint(it.second, it.first == current()) }
        for ((id, name) in options) {
            val chip = chip(name) {
                pick(id)
                repaint()
            }
            all.add(id to chip)
            flow.addView(chip)
        }
        // chips that do something sit in the same rows, never chosen
        for ((name, act) in more) flow.addView(chip(name, act))
        repaint()
        add(into, flow, 8)
    }

    /** A quiet way out under the step that matters: words alone, so it does not compete with the button. */
    fun link(into: LinearLayout, value: String, color: Int = Palette.LINK, click: () -> Unit) =
        add(into, label(Tongue.tr(value), 13.5f, color, true).apply {
            gravity = Gravity.CENTER
            minHeight = dp(48)
            background = ripple(shape(0, 24), 24)
            isClickable = true
            isFocusable = true
            setOnClickListener { click() }
        }, 6)

    /** The one thing a page is for: a wide pill nothing else competes with. */
    fun primary(into: LinearLayout, icon: String, value: String, click: () -> Unit) = add(into, line().apply {
        gravity = Gravity.CENTER
        minimumHeight = dp(54)
        background = ripple(blue(27), 27)
        isClickable = true
        isFocusable = true
        addView(IconView(context, icon, -1, 20), LinearLayout.LayoutParams(dp(20), dp(20)))
        addView(label(Tongue.tr(value), 15.5f, -1, true), LinearLayout.LayoutParams(-2, -2).apply { marginStart = dp(10) })
        Motion.press(this, 0.97f)
        setOnClickListener { click() }
    }, 12)

    /** Chips that each do something. */
    fun actions(into: LinearLayout, actions: List<Pair<String, () -> Unit>>) {
        val flow = Flow(context, dp(6))
        for ((name, act) in actions) flow.addView(chip(name, act))
        add(into, flow, 8)
    }

    fun switch(into: LinearLayout, icon: String?, title: String, hint: String, on: Boolean,
        set: (Boolean) -> Unit): Card {
        val toggle = Toggle(context, on).apply { contentDescription = Tongue.tr(title) }
        return card(into, icon, title, hint, toggle) {
            toggle.on = !toggle.on
            set(toggle.on)
        }
    }

    /** A switch kept in the settings under [key]. */
    fun option(into: LinearLayout, icon: String, title: String, hint: String, key: String, start: Boolean,
        changed: () -> Unit = {}) = switch(into, icon, title, hint, prefs.getBoolean(key, start)) {
        prefs.edit().putBoolean(key, it).apply()
        changed()
    }

    /** A card of chips kept in the settings under [key]. */
    fun pick(into: LinearLayout, icon: String, title: String, hint: String, key: String, start: String,
        options: List<Pair<String, String>>, changed: () -> Unit = {}) {
        val card = card(into, icon, title, hint)
        chips(card.body, options, { prefs.getString(key, start) ?: start }, key = key) {
            prefs.edit().putString(key, it).apply()
            changed()
        }
    }

    /** The segmented control under the header. */
    fun tabs(into: LinearLayout, names: List<String>, at: Int, top: Int = 14, pick: (Int) -> Unit) =
        add(into, segments(names, at, names.joinToString(), pick), top)

    fun field(hint: String) = EditText(context).apply {
        this.hint = Tongue.tr(hint)
        textSize = 15f
        setTextColor(Palette.TEXT)
        setHintTextColor(Palette.GREY)
        background = shape(Palette.CARD, 26, Palette.EDGE)
        setPadding(dp(16), dp(12), dp(16), dp(12))
    }

    fun search(into: LinearLayout, hint: String, changed: (String) -> Unit) {
        val field = field(hint).apply {
            maxLines = 1
            setSingleLine()
            contentDescription = Tongue.tr(hint)
        }
        field.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
            override fun afterTextChanged(s: Editable?) = changed(s.toString())
        })
        add(into, field, 12)
    }
}

/** Children side by side, going on to the next line when one is full: the chips of a card. */
class Flow(context: Context, private val gap: Int) : ViewGroup(context) {
    private fun walk(wide: Int, place: Boolean): Int {
        // what is put away takes no room and no gap
        val shown = (0 until childCount).map { getChildAt(it) }.filter { it.visibility != View.GONE }
        if (!place) shown.forEach {
            it.measure(MeasureSpec.makeMeasureSpec(wide, MeasureSpec.AT_MOST),
                MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED))
        }
        val starts = lineStarts(shown.map { it.measuredWidth }, wide, gap)
        var x = 0
        var y = 0
        var tall = 0
        shown.forEachIndexed { i, child ->
            if (i > 0 && i in starts) {
                x = 0
                y += tall + gap
                tall = 0
            }
            if (place) child.layout(x, y, x + child.measuredWidth, y + child.measuredHeight)
            x += child.measuredWidth + gap
            tall = maxOf(tall, child.measuredHeight)
        }
        return y + tall
    }

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        val wide = MeasureSpec.getSize(widthSpec)
        setMeasuredDimension(wide, walk(wide, false))
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        walk(r - l, true)
    }
}

/** The blue on/off switch of the desktop window. */
class Toggle(context: Context, start: Boolean) : View(context) {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val box = RectF()
    private val motion = Motion.on(context)
    private var changed = 0L
    var on = start
        set(value) {
            if (field == value) return
            field = value
            changed = SystemClock.uptimeMillis()
            invalidate()
        }

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        val dp = resources.displayMetrics.density
        setMeasuredDimension((46 * dp).toInt(), (28 * dp).toInt())
    }

    override fun onDraw(canvas: Canvas) {
        val t = if (motion) Motion.out((SystemClock.uptimeMillis() - changed) / 160f) else 1f
        if (t < 1f) postInvalidateOnAnimation()
        val at = if (on) t else 1f - t
        val h = height.toFloat()
        box.set(0f, 0f, width.toFloat(), h)
        paint.color = Motion.mix(Palette.CHIP, Palette.BLUE_TOP, at)
        canvas.drawRoundRect(box, h / 2, h / 2, paint)
        paint.color = -1
        canvas.drawCircle(h / 2 + (width - h) * at, h / 2, h / 2 - 3 * resources.displayMetrics.density, paint)
    }
}

class IconView(context: Context, icon: String, private val color: Int, private val size: Int,
               private val filled: Boolean = false) : View(context) {
    private val icons = Icons()
    var icon = icon
        set(value) {
            if (field != value) {
                field = value
                invalidate()
            }
        }
    private var born = 0L

    /** The lines are drawn in, as by a pen: how a section says it was chosen. */
    fun drawOn() {
        born = SystemClock.uptimeMillis()
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        val t = if (born == 0L) 1f else (SystemClock.uptimeMillis() - born) / 460f
        icons.drawn = Motion.out(t)
        icons.draw(canvas, icon, width / 2f, height / 2f, size * resources.displayMetrics.density, color, filled, true)
        if (t < 1f) postInvalidateOnAnimation()
    }
}

/** A download's or a job's progress. */
class Bar(context: Context) : View(context) {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val box = RectF()
    var percent = 0
        set(value) {
            if (field != value) {
                field = value
                invalidate()
            }
        }

    override fun onMeasure(widthSpec: Int, heightSpec: Int) =
        setMeasuredDimension(MeasureSpec.getSize(widthSpec), (6 * resources.displayMetrics.density).toInt())

    override fun onDraw(canvas: Canvas) {
        val h = height.toFloat()
        box.set(0f, 0f, width.toFloat(), h)
        paint.color = Palette.CHIP
        canvas.drawRoundRect(box, h / 2, h / 2, paint)
        box.right = width * percent.coerceIn(0, 100) / 100f
        paint.color = Palette.BLUE_TOP
        canvas.drawRoundRect(box, h / 2, h / 2, paint)
    }
}

/**
 * The glowing card at the top of the desktop window: one line of words over a dotted waveform.
 * The wave moves for a few seconds and then rests, so an open page costs no battery.
 */
class Hero(context: Context, private val words: () -> String) : View(context) {
    private val dp = resources.displayMetrics.density
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val box = RectF()
    private val born = SystemClock.uptimeMillis()
    private val motion = Motion.on(context)
    private var glow: Shader? = null

    override fun onMeasure(widthSpec: Int, heightSpec: Int) =
        setMeasuredDimension(MeasureSpec.getSize(widthSpec), (132 * dp).toInt())

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        glow = LinearGradient(0f, 0f, w.toFloat(), h.toFloat(),
            intArrayOf(0xFF22C7E8.toInt(), 0xFF3B8BF4.toInt(), 0xFF8B5CF6.toInt()), null, Shader.TileMode.CLAMP)
    }

    override fun onDraw(canvas: Canvas) {
        val age = if (motion) minOf(SystemClock.uptimeMillis() - born, LIFE) else LIFE
        box.set(8 * dp, 8 * dp, width - 8 * dp, height - 8 * dp)
        val round = 22 * dp
        paint.style = Paint.Style.STROKE
        paint.color = -1
        paint.shader = glow
        // widening strokes, each faint, add up to a soft glow without a blur
        for (i in 6 downTo 1) {
            paint.strokeWidth = i * 2.6f * dp
            paint.alpha = 14
            canvas.drawRoundRect(box, round, round, paint)
        }
        paint.shader = null
        paint.style = Paint.Style.FILL
        paint.color = 0xFF0D1018.toInt()
        canvas.drawRoundRect(box, round, round, paint)
        paint.style = Paint.Style.STROKE
        paint.strokeWidth = 1.4f * dp
        paint.color = -1
        paint.shader = glow
        canvas.drawRoundRect(box, round, round, paint)
        paint.shader = null
        paint.style = Paint.Style.FILL
        val text = Tongue.tr(words())
        paint.textAlign = Paint.Align.CENTER
        paint.textSize = 16 * dp
        val wide = paint.measureText(text)
        if (wide > box.width() - 24 * dp) paint.textSize *= (box.width() - 24 * dp) / wide
        canvas.drawText(text, width / 2f, height * 0.4f, paint)
        paint.shader = glow
        val step = 5 * dp
        val count = minOf(52, (box.width() / step).toInt() - 6)
        val left = width / 2f - count * step / 2
        for (i in 0 until count) {
            val envelope = sin(Math.PI * (i + 0.5) / count).toFloat()
            val level = abs(sin(i * 0.45f - age / 180f)) * abs(sin(i * 0.21f + 0.6f)) * envelope
            val reach = (level * 3.6f).toInt()
            for (k in -reach..reach) canvas.drawCircle(left + i * step, height * 0.68f + k * 4 * dp, 1.3f * dp, paint)
        }
        paint.shader = null
        if (age < LIFE) postInvalidateDelayed(33)
    }

    private companion object {
        const val LIFE = 4000L
    }
}
