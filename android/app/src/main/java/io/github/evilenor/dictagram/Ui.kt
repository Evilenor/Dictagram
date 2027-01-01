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

/** The desktop window's colors, sampled from it. */
object Palette {
    const val WINDOW = 0xFF1A1A22.toInt()
    const val CARD = 0xFF0C0C0F.toInt()
    const val EDGE = 0xFF26272E.toInt()
    const val CHIP = 0xFF2C2C2E.toInt()
    const val CIRCLE = 0xFF202022.toInt()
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

    fun title(into: LinearLayout, value: String) =
        add(into, label(value, 13f, Palette.LINK, true).apply { setPadding(dp(6), 0, 0, 0) }, 22)

    fun note(into: LinearLayout, value: String) =
        add(into, label(value, 12.5f, Palette.GREY).apply { setPadding(dp(6), 0, dp(6), 0) }, 8)

    /** A card: a round icon, a title and a line under it; what the caller adds to its body goes below them. */
    fun card(into: LinearLayout, icon: String?, title: String, hint: String = "", end: View? = null,
        click: (() -> Unit)? = null): Card {
        val root = line().apply {
            gravity = Gravity.TOP
            setPadding(dp(14), dp(14), dp(14), dp(14))
            val back = shape(Palette.CARD, 22, Palette.EDGE)
            background = if (click == null) back else ripple(back, 22)
            if (click != null) setOnClickListener { click() }
        }
        if (icon != null) root.addView(IconView(context, icon, Palette.TEXT, 20).apply {
            background = shape(Palette.CIRCLE, 20)
        }, LinearLayout.LayoutParams(dp(40), dp(40)).apply { marginEnd = dp(12) })
        val body = column()
        root.addView(body, LinearLayout.LayoutParams(0, -2, 1f))
        val head = line().apply { minimumHeight = dp(40) }
        val words = column()
        val name = label(title, 15.5f)
        val under = label(hint, 12.5f, Palette.GREY)
        // a name in Persian or Arabic keeps its letters' order but starts where the other rows start
        name.textAlignment = View.TEXT_ALIGNMENT_VIEW_START
        under.textAlignment = View.TEXT_ALIGNMENT_VIEW_START
        words.addView(name)
        words.addView(under)
        if (hint.isEmpty()) under.visibility = View.GONE
        head.addView(words, LinearLayout.LayoutParams(0, -2, 1f))
        if (end != null) head.addView(end, LinearLayout.LayoutParams(-2, -2).apply { marginStart = dp(10) })
        body.addView(head, -1, -2)
        add(into, root, 10)
        return Card(root, body, name, under)
    }

    fun chip(value: String, click: () -> Unit) = label(value, 13.5f, Palette.TEXT, true).apply {
        gravity = Gravity.CENTER
        minHeight = dp(40)
        minWidth = dp(60)
        setPadding(dp(16), 0, dp(16), 0)
        background = ripple(shape(Palette.CHIP, 20), 20)
        isClickable = true
        isFocusable = true
        setOnClickListener { click() }
    }

    /** A chip with a small drawing before its words. */
    fun iconChip(icon: String, value: String, click: () -> Unit) = line().apply {
        gravity = Gravity.CENTER
        minimumHeight = dp(40)
        setPadding(dp(13), 0, dp(15), 0)
        background = ripple(shape(Palette.CHIP, 20), 20)
        isClickable = true
        isFocusable = true
        addView(IconView(context, icon, Palette.TEXT, 16), LinearLayout.LayoutParams(dp(16), dp(16)))
        addView(label(value, 13.5f, Palette.TEXT, true), LinearLayout.LayoutParams(-2, -2).apply { marginStart = dp(7) })
        setOnClickListener { click() }
    }

    fun paint(chip: View, on: Boolean) {
        chip.background = ripple(if (on) blue(20) else shape(Palette.CHIP, 20), 20)
        chip.isSelected = on
    }

    /** Chips of which one is chosen. */
    fun chips(into: LinearLayout, options: List<Pair<String, String>>, current: () -> String,
        more: List<Pair<String, () -> Unit>> = emptyList(), pick: (String) -> Unit) {
        val flow = Flow(context, dp(8))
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
        add(into, flow, 10)
    }

    /** A quiet way out under the step that matters: words alone, so it does not compete with the button. */
    fun link(into: LinearLayout, value: String, color: Int = Palette.LINK, click: () -> Unit) =
        add(into, label(value, 13.5f, color, true).apply {
            gravity = Gravity.CENTER
            minHeight = dp(48)
            background = ripple(shape(0, 24), 24)
            isClickable = true
            isFocusable = true
            setOnClickListener { click() }
        }, 6)

    /** Chips that each do something. */
    fun actions(into: LinearLayout, actions: List<Pair<String, () -> Unit>>) {
        val flow = Flow(context, dp(8))
        for ((name, act) in actions) flow.addView(chip(name, act))
        add(into, flow, 10)
    }

    fun switch(into: LinearLayout, icon: String?, title: String, hint: String, on: Boolean, set: (Boolean) -> Unit) {
        val toggle = Toggle(context, on).apply { contentDescription = title }
        card(into, icon, title, hint, toggle) {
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
        chips(card.body, options, { prefs.getString(key, start) ?: start }) {
            prefs.edit().putString(key, it).apply()
            changed()
        }
    }

    /** The segmented control under the header. */
    fun tabs(into: LinearLayout, names: List<String>, at: Int, top: Int = 14, pick: (Int) -> Unit) {
        val bar = line().apply {
            background = shape(Palette.CARD, 24, Palette.EDGE)
            setPadding(dp(4), dp(4), dp(4), dp(4))
        }
        names.forEachIndexed { i, name ->
            val tab = label(name, 13f, Palette.TEXT, i == at).apply {
                gravity = Gravity.CENTER
                maxLines = 1
                background = ripple(if (i == at) blue(20) else shape(0, 20), 20)
                setPadding(dp(6), 0, dp(6), 0)
                setOnClickListener { pick(i) }
            }
            // each takes its word's width and an equal share of what is left: a long name is not squeezed to the edges
            bar.addView(tab, LinearLayout.LayoutParams(-2, dp(40), 1f))
        }
        add(into, bar, top)
    }

    fun field(hint: String) = EditText(context).apply {
        this.hint = hint
        textSize = 15f
        setTextColor(Palette.TEXT)
        setHintTextColor(Palette.GREY)
        background = shape(Palette.CARD, 22, Palette.EDGE)
        setPadding(dp(18), dp(13), dp(18), dp(13))
    }

    fun search(into: LinearLayout, hint: String, changed: (String) -> Unit) {
        val field = field(hint).apply {
            maxLines = 1
            setSingleLine()
            contentDescription = hint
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
    override fun onDraw(canvas: Canvas) =
        icons.draw(canvas, icon, width / 2f, height / 2f, size * resources.displayMetrics.density, color, filled)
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
        val text = words()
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
