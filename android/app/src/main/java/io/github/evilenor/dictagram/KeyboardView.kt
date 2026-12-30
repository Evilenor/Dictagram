package io.github.evilenor.dictagram

import android.annotation.SuppressLint
import android.content.Context
import android.content.res.Configuration
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.media.AudioManager
import android.util.Log
import android.util.SparseArray
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import kotlin.math.abs

/** The colors of the keyboard, following the phone's light or dark mode. */
class Theme(context: Context) {
    private val dark = context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK !=
        Configuration.UI_MODE_NIGHT_NO
    val back = if (dark) 0xFF141414.toInt() else 0xFFE8EAED.toInt()
    val key = if (dark) 0xFF232323.toInt() else 0xFFFFFFFF.toInt()
    val pressed = if (dark) 0xFF424242.toInt() else 0xFFC9CDD3.toInt()
    val bar = if (dark) 0xFF212121.toInt() else 0xFFF4F5F7.toInt()
    val text = if (dark) 0xFFFFFFFF.toInt() else 0xFF17181A.toInt()
    val faint = if (dark) 0xFF777777.toInt() else 0xFF80848B.toInt()
}

/**
 * The keys, drawn on one canvas: toolbar, letters or symbols, and the arrow row.
 * Sizes are those of SwiftKey on a 411 dp wide phone (docs/android/05).
 */
class KeyboardView(context: Context, private val send: (Act, String) -> Unit) : View(context) {
    private enum class Zone { BAR, KEYS, ARROWS }
    private class Cell(val key: Key, val zone: Zone) { val box = RectF() }
    private class Touch(val cell: Cell, val x0: Float) {
        var done = false
        var cursor = false
        var at = x0 // where the cursor last stepped
        var choice = -1 // picked entry of the long-press popup
        var words = 0
        var repeats = 0
        var task: Runnable? = null
    }

    private val dp = resources.displayMetrics.density
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val icons = Icons()
    private val logo = BitmapFactory.decodeResource(resources, R.drawable.icon)
    private val touches = SparseArray<Touch>()
    private val audio = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    private var theme = Theme(context)
    private var rows = emptyList<Pair<Zone, List<Cell>>>()
    private var persian = Models.prefs(context).getBoolean("persian", false)
    private var symbols = false
    private var page = 0
    private var shift = 0 // off, once, locked
    private var shiftedAt = 0L
    private var numbers = false
    private var arrows = true
    private var popups = true
    private var haptics = true
    private var sound = false

    /** the icon of the enter key, from the text field */
    var enter = "enter"
        set(value) { field = value; invalidate() }
    /** password field: no key popups */
    var secret = false

    init { reload() }

    fun reload() {
        val prefs = Models.prefs(context)
        numbers = prefs.getBoolean("numbers", false)
        arrows = prefs.getBoolean("arrows", true)
        popups = prefs.getBoolean("popups", true)
        haptics = prefs.getBoolean("haptics", true)
        sound = prefs.getBoolean("sound", false)
        theme = Theme(context)
        symbols = false
        page = 0
        shift = 0
        build()
    }

    fun autoShift(on: Boolean) {
        if (shift == 2 || persian || symbols) return
        shift = if (on) 1 else 0
        invalidate()
    }

    private fun build() {
        fun cells(zone: Zone, keys: List<Key>) = zone to keys.map { Cell(it, zone) }
        val letters = when {
            symbols -> Layouts.symbols(page, persian)
            persian -> Layouts.persian()
            else -> Layouts.english()
        }
        val bar = listOf(Key("emoji", Act.EMOJI), Key("clipboard", Act.PASTE), Key("logo", Act.MIC),
            Key("globe", Act.LANGUAGE), Key("gear", Act.SETTINGS))
        val list = mutableListOf(cells(Zone.BAR, bar))
        if (numbers && !symbols) list.add(cells(Zone.KEYS, Layouts.digits(persian)))
        letters.forEach { list.add(cells(Zone.KEYS, it)) }
        if (arrows) {
            // right-to-left layouts have the two side arrows the other way round
            val sides = listOf(Key("left", Act.LEFT), Key("right", Act.RIGHT))
            list.add(cells(Zone.ARROWS,
                listOf(Key("up", Act.UP), Key("down", Act.DOWN)) + if (persian) sides.reversed() else sides))
        }
        rows = list
        if (measuredHeight != total()) requestLayout()
        if (width > 0) place()
        invalidate()
    }

    private fun landscape() = resources.displayMetrics.widthPixels > resources.displayMetrics.heightPixels
    private fun tall(zone: Zone): Float = dp * when (zone) {
        Zone.BAR -> if (landscape()) 36 else 42
        Zone.KEYS -> if (landscape()) 40 else 52
        Zone.ARROWS -> if (landscape()) 32 else 44
    }
    private fun total(): Int = rows.sumOf { tall(it.first).toInt() }

    override fun onMeasure(widthSpec: Int, heightSpec: Int) =
        setMeasuredDimension(MeasureSpec.getSize(widthSpec), total())

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        place()
        // for the emulator test, which taps keys by their place on the screen
        post { val at = IntArray(2); getLocationOnScreen(at); Log.i("Dictagram", "keys top=${at[1]}") }
    }

    private fun place() {
        var y = 0f
        for ((zone, row) in rows) {
            val h = tall(zone)
            val sum = row.sumOf { it.key.weight.toDouble() }.toFloat()
            val unit = width / if (zone == Zone.KEYS) maxOf(sum, 10f) else sum
            var x = (width - sum * unit) / 2
            for (cell in row) {
                cell.box.set(x, y, x + cell.key.weight * unit, y + h)
                x += cell.key.weight * unit
            }
            y += h
        }
    }

    private fun held(cell: Cell): Boolean {
        for (i in 0 until touches.size()) if (touches.valueAt(i).cell === cell) return true
        return false
    }

    private fun shown(label: String): String {
        val upper = if (shift > 0 && !persian && !symbols && label.length == 1) label.uppercase() else label
        // a bare combining mark is drawn on a stroke, so it can be seen
        val mark = upper.length == 1 && Character.getType(upper[0]) == Character.NON_SPACING_MARK.toInt()
        return if (mark) "\u0640$upper" else upper
    }

    private fun write(c: Canvas, value: String, x: Float, baseline: Float, size: Float, color: Int) {
        paint.color = color
        paint.textSize = size * dp
        paint.textAlign = Paint.Align.CENTER
        c.drawText(value, x, baseline, paint)
    }

    private fun middle(c: Canvas, value: String, x: Float, y: Float, size: Float, color: Int) {
        paint.textSize = size * dp
        write(c, value, x, y - (paint.ascent() + paint.descent()) / 2, size, color)
    }

    override fun onDraw(canvas: Canvas) {
        canvas.drawColor(theme.back)
        val box = RectF()
        for ((zone, row) in rows) {
            if (zone == Zone.BAR) {
                paint.color = theme.bar
                canvas.drawRect(0f, row[0].box.top, width.toFloat(), row[0].box.bottom, paint)
            }
            for (cell in row) draw(canvas, cell, box)
        }
        for (i in 0 until touches.size()) popup(canvas, touches.valueAt(i), box)
    }

    private fun draw(c: Canvas, cell: Cell, box: RectF) {
        val key = cell.key
        val x = cell.box.centerX()
        val y = cell.box.centerY()
        if (cell.zone == Zone.ARROWS) {
            return icons.draw(c, key.label, x, y, 22 * dp, if (held(cell)) theme.faint else theme.text)
        }
        if (cell.zone == Zone.BAR) {
            if (held(cell)) {
                paint.color = theme.pressed
                c.drawCircle(x, y, 19 * dp, paint)
            }
            if (key.act == Act.MIC) {
                box.set(x - 15 * dp, y - 15 * dp, x + 15 * dp, y + 15 * dp)
                paint.color = -1
                c.drawBitmap(logo, null, box, paint)
            } else icons.draw(c, key.label, x, y, 23 * dp, theme.text)
            return
        }
        box.set(cell.box)
        box.inset(1.7f * dp, 2 * dp)
        if (key.act == Act.SHIFT) box.right -= 8 * dp
        if (key.act == Act.DELETE && key.weight > 1f) box.left += 8 * dp
        paint.color = if (held(cell)) theme.pressed else theme.key
        c.drawRoundRect(box, 6 * dp, 6 * dp, paint)
        val cx = box.centerX()
        val cy = box.centerY()
        when (key.act) {
            Act.SHIFT -> icons.draw(c, if (shift == 2) "lock" else "shift", cx, cy, 24 * dp, theme.text, shift > 0)
            Act.DELETE -> icons.draw(c, "delete", cx, cy, 24 * dp, theme.text)
            Act.ENTER -> icons.draw(c, enter, cx, cy, 24 * dp, theme.text)
            Act.EMOJI -> icons.draw(c, "emoji", cx, cy, 24 * dp, theme.text)
            Act.SYMBOLS, Act.PAGE -> middle(c, key.label, cx, cy, 18f, theme.text)
            Act.SPACE -> if (key.label == "space") middle(c, "␣", cx, cy, 22f, theme.faint) else {
                middle(c, key.label, cx, cy, 16f, theme.faint)
                icons.draw(c, "left", box.left + 16 * dp, cy, 16 * dp, theme.faint)
                icons.draw(c, "right", box.right - 16 * dp, cy, 16 * dp, theme.faint)
            }
            else -> {
                val text = shown(key.label)
                val persianLetter = text[0] in '\u0600'..'\u06ff'
                val size = if (persianLetter) 24f else 26f
                if (key.hint == Layouts.MIC_HINT) icons.draw(c, "mic", cx, box.top + 11 * dp, 13 * dp, theme.faint)
                else if (key.hint.isNotEmpty()) {
                    val hint = if (key.hint.length == 1) shown(key.hint) else key.hint
                    write(c, hint, cx, box.top + 15 * dp, 12.5f, theme.faint)
                }
                when {
                    text.length > 2 -> write(c, text, cx, box.bottom - 6 * dp, 12f, theme.text)
                    key.hint.isEmpty() -> middle(c, text, cx, cy, size, theme.text)
                    // letters sit low in the key, under the hint
                    else -> write(c, text, cx, box.bottom - (if (persianLetter) 13 else 9) * dp, size, theme.text)
                }
            }
        }
    }

    /** The bubble above a pressed key: the letter itself, or the choices of a long press. */
    private fun popup(c: Canvas, t: Touch, box: RectF) {
        val key = t.cell.key
        if (secret || t.cell.zone != Zone.KEYS || key.act != Act.TEXT) return
        val choices = if (t.choice >= 0) key.more else if (popups && key.label.length == 1) listOf(key.label) else return
        area(t, choices.size, box)
        paint.color = theme.pressed
        c.drawRoundRect(box, 8 * dp, 8 * dp, paint)
        val cell = box.width() / choices.size
        choices.forEachIndexed { i, choice ->
            val x = box.left + cell * (i + 0.5f)
            if (i == t.choice) {
                paint.color = 0xFF2F6FD0.toInt()
                c.drawRoundRect(x - cell / 2 + 2 * dp, box.top + 4 * dp, x + cell / 2 - 2 * dp, box.bottom - 4 * dp,
                    6 * dp, 6 * dp, paint)
            }
            middle(c, shown(choice), x, box.centerY(), 27f, if (i == t.choice) -1 else theme.text)
        }
    }

    private fun area(t: Touch, count: Int, out: RectF) {
        val cell = 42 * dp
        val wide = maxOf(cell * count, t.cell.box.width() + 6 * dp)
        val first = if (count == 1) wide / 2 else cell / 2
        val left = (t.cell.box.centerX() - first).coerceIn(0f, maxOf(0f, width - wide))
        val top = maxOf(0f, t.cell.box.top - 52 * dp)
        out.set(left, top, left + wide, top + 54 * dp)
    }

    private fun feedback(key: Key) {
        if (haptics) performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
        if (sound) audio.playSoundEffect(when (key.act) {
            Act.SPACE -> AudioManager.FX_KEYPRESS_SPACEBAR
            Act.DELETE -> AudioManager.FX_KEYPRESS_DELETE
            Act.ENTER -> AudioManager.FX_KEYPRESS_RETURN
            else -> AudioManager.FX_KEYPRESS_STANDARD
        }, 0.5f)
    }

    private fun type(text: String) {
        send(Act.TEXT, if (shift > 0 && !persian && !symbols) text.uppercase() else text)
        if (shift == 1) shift = 0
    }

    private fun switchLanguage() {
        persian = !persian
        symbols = false
        shift = 0
        Models.prefs(context).edit().putBoolean("persian", persian).apply()
        build()
    }

    private fun commit(key: Key) {
        when (key.act) {
            Act.SHIFT -> {
                val now = System.currentTimeMillis()
                shift = if (shift == 1 && now - shiftedAt < 350) 2 else if (shift == 0) 1 else 0
                shiftedAt = now
            }
            Act.SYMBOLS -> { symbols = !symbols; page = 0; build() }
            Act.PAGE -> { page = 1 - page; build() }
            Act.LANGUAGE -> switchLanguage()
            Act.TEXT -> type(key.out)
            else -> send(key.act, "")
        }
        invalidate()
    }

    private fun press(id: Int, x: Float, y: Float) {
        val cell = rows.asSequence().flatMap { it.second }.firstOrNull { it.box.contains(x, y) } ?: return
        // fast typing overlaps fingers: the earlier key goes in first
        for (i in 0 until touches.size()) {
            val t = touches.valueAt(i)
            val act = t.cell.key.act
            if (t.done || t.cursor || (act != Act.TEXT && act != Act.SPACE)) continue
            t.done = true
            if (t.choice >= 0) type(t.cell.key.more[t.choice]) else commit(t.cell.key)
            t.choice = -1
        }
        val key = cell.key
        val touch = Touch(cell, x)
        touches.put(id, touch)
        feedback(key)
        when (key.act) {
            Act.DELETE, Act.LEFT, Act.UP, Act.DOWN, Act.RIGHT -> {
                touch.done = true
                commit(key)
                val again = object : Runnable {
                    override fun run() {
                        if (touches.get(id) !== touch) return
                        // a long hold on delete goes on word by word
                        if (key.act == Act.DELETE && ++touch.repeats > 24) {
                            send(Act.SELECT_WORDS, "1")
                            send(Act.DELETE_SELECTED, "")
                            postDelayed(this, 160)
                        } else {
                            commit(key)
                            postDelayed(this, 60)
                        }
                    }
                }
                touch.task = again
                postDelayed(again, 400)
            }
            Act.SPACE -> later(touch, 300) { touch.cursor = true; feedback(key) }
            else -> if (key.hint == Layouts.MIC_HINT) {
                later(touch, HOLD) { touch.done = true; feedback(key); send(Act.MIC, "") }
            } else if (key.more.isNotEmpty()) {
                later(touch, HOLD) { touch.choice = 0; feedback(key) }
            }
        }
        invalidate()
    }

    private fun later(touch: Touch, after: Long, run: () -> Unit) {
        val task = Runnable { if (!touch.done) { run(); invalidate() } }
        touch.task = task
        postDelayed(task, after)
    }

    private fun move(id: Int, x: Float) {
        val t = touches.get(id) ?: return
        val act = t.cell.key.act
        if (act == Act.SPACE) {
            if (t.cursor) {
                while (abs(x - t.at) > 10 * dp) {
                    val right = x > t.at
                    t.at += if (right) 10 * dp else -10 * dp
                    send(if (right) Act.RIGHT else Act.LEFT, "")
                }
            } else if (abs(x - t.x0) > 24 * dp) {
                t.task?.let { removeCallbacks(it) } // a swipe, not a hold
            }
        } else if (act == Act.DELETE) {
            // sliding left from delete selects whole words; they go when the finger lifts
            val words = maxOf(0, ((t.x0 - x) / (28 * dp)).toInt())
            if (words != t.words) {
                t.task?.let { removeCallbacks(it) }
                t.words = words
                send(Act.SELECT_WORDS, words.toString())
            }
        } else if (t.choice >= 0 && abs(x - t.x0) > 8 * dp) {
            val box = RectF()
            val count = t.cell.key.more.size
            area(t, count, box)
            t.choice = ((x - box.left) / (box.width() / count)).toInt().coerceIn(0, count - 1)
            invalidate()
        }
    }

    private fun lift(id: Int, x: Float) {
        val t = touches.get(id) ?: return
        t.task?.let { removeCallbacks(it) }
        touches.remove(id)
        val key = t.cell.key
        when {
            key.act == Act.DELETE -> if (t.words > 0) send(Act.DELETE_SELECTED, "")
            t.done || t.cursor -> {}
            t.choice >= 0 -> type(key.more[t.choice])
            key.act == Act.SPACE && abs(x - t.x0) > 40 * dp -> switchLanguage()
            else -> commit(key)
        }
        invalidate()
    }

    private fun cancel() {
        for (i in 0 until touches.size()) touches.valueAt(i).task?.let { removeCallbacks(it) }
        touches.clear()
        invalidate()
    }

    override fun onDetachedFromWindow() {
        cancel()
        super.onDetachedFromWindow()
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        val i = e.actionIndex
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> press(e.getPointerId(i), e.getX(i), e.getY(i))
            MotionEvent.ACTION_MOVE -> for (n in 0 until e.pointerCount) move(e.getPointerId(n), e.getX(n))
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> lift(e.getPointerId(i), e.getX(i))
            MotionEvent.ACTION_CANCEL -> cancel()
        }
        return true
    }

    private companion object {
        /** long press, as set on the owner's keyboard */
        const val HOLD = 450L
    }
}
