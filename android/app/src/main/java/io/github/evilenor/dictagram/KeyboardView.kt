package io.github.evilenor.dictagram

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.util.SparseArray
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View

enum class Act { TEXT, SHIFT, DELETE, ENTER, SPACE, SYMBOLS, LANGUAGE, MIC, SETTINGS, LEFT, UP, DOWN, RIGHT }

class Key(val label: String, val act: Act = Act.TEXT, val weight: Float = 1f, val alt: String = "", val out: String = label) {
    val box = RectF()
}

private fun chars(keys: String, alts: String = ""): List<Key> {
    val other = alts.split('|')
    return keys.split(' ').mapIndexed { i, k -> Key(k, alt = other.getOrElse(i) { "" }) }
}

/** The keys, drawn on one canvas: English and Persian, symbols, arrows and the microphone. */
class KeyboardView(context: Context, private val send: (Act, String) -> Unit) : View(context) {
    private class Touch(val key: Key, var x: Float) {
        var done = false
        var task: Runnable? = null
    }

    private val dp = resources.displayMetrics.density
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val icon = BitmapFactory.decodeResource(resources, R.drawable.icon)
    private val touches = SparseArray<Touch>()
    private var rows = emptyList<List<Key>>()
    private var persian = Models.prefs(context).getBoolean("persian", false)
    private var symbols = false
    private var numbers = false
    private var haptics = true
    private var shift = 0 // off, once, locked
    private var shiftedAt = 0L

    init { reload() }

    fun reload() {
        numbers = Models.prefs(context).getBoolean("numbers", false)
        haptics = Models.prefs(context).getBoolean("haptics", true)
        symbols = false
        shift = 0
        build()
    }

    fun autoShift(on: Boolean) {
        if (shift == 2 || persian || symbols) return
        shift = if (on) 1 else 0
        invalidate()
    }

    private fun build() {
        val top = listOf(Key("mic", Act.MIC, 2f), Key("←", Act.LEFT), Key("↑", Act.UP), Key("↓", Act.DOWN), Key("→", Act.RIGHT), Key("⚙", Act.SETTINGS))
        val delete = Key("⌫", Act.DELETE, if (persian && !symbols) 2f else 1.5f)
        val letters = when {
            symbols && persian -> listOf(chars("۱ ۲ ۳ ۴ ۵ ۶ ۷ ۸ ۹ ۰", "1|2|3|4|5|6|7|8|9|0"), chars("@ # \$ _ & - + ( ) /"), chars("« » * : ؛ ! ؟ ٪ ،") + delete)
            symbols -> listOf(chars("1 2 3 4 5 6 7 8 9 0"), chars("@ # \$ _ & - + ( ) /"), chars("= * \" ' : ; ! ? %") + delete)
            persian -> listOf(
                chars("ض ص ث ق ف غ ع ه خ ح ج چ", "۱|۲|۳|۴|۵|۶|۷|۸|۹|۰"),
                chars("ش س ی ب ل ا ت ن م ک گ", "||ئ|||آ|ة"),
                chars("ظ ط ز ر ذ د پ و", "||ژ||أ|ء||ؤ") + delete)
            else -> listOf(
                chars("q w e r t y u i o p", "1|2|3|4|5|6|7|8|9|0"),
                chars("a s d f g h j k l", "@|#|\$|_|&|-|+|(|)"),
                listOf(Key("⇧", Act.SHIFT, 1.5f)) + chars("z x c v b n m", "*|\"|'|:|;|!|?") + delete)
        }
        val bottom = listOf(
            Key(if (!symbols) "?123" else if (persian) "ابپ" else "ABC", Act.SYMBOLS, 1.5f),
            Key("🌐", Act.LANGUAGE),
            if (persian) Key("نیم‌فاصله", out = "\u200c") else Key(",", alt = "'"),
            Key(if (persian) "فارسی" else "English", Act.SPACE, 4f),
            Key(".", alt = if (persian) "،" else "?"),
            Key("⏎", Act.ENTER, 1.5f))
        val digits = if (numbers && !symbols) listOf(chars(if (persian) "۱ ۲ ۳ ۴ ۵ ۶ ۷ ۸ ۹ ۰" else "1 2 3 4 5 6 7 8 9 0")) else emptyList()
        rows = listOf(top) + digits + letters + listOf(bottom)
        requestLayout()
        if (width > 0) place()
        invalidate()
    }

    private fun rowHeight(): Float {
        val wide = resources.displayMetrics.widthPixels > resources.displayMetrics.heightPixels
        return (if (wide) 40 else 52) * dp
    }

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        val row = rowHeight()
        setMeasuredDimension(MeasureSpec.getSize(widthSpec), (row * 0.85f + row * (rows.size - 1) + 4 * dp).toInt())
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) = place()

    private fun place() {
        var y = 0f
        rows.forEachIndexed { i, row ->
            val h = if (i == 0) rowHeight() * 0.85f else rowHeight()
            val sum = row.sumOf { it.weight.toDouble() }.toFloat()
            val full = i == 0 || i == rows.lastIndex
            val unit = width / if (full) sum else maxOf(sum, if (persian && !symbols) 12f else 10f)
            var x = (width - sum * unit) / 2
            for (key in row) {
                key.box.set(x, y, x + key.weight * unit, y + h)
                x += key.weight * unit
            }
            y += h
        }
    }

    override fun onDraw(canvas: Canvas) {
        if (rows.isEmpty()) return
        canvas.drawColor(0xFF0C0C0F.toInt())
        val box = RectF()
        rows.forEachIndexed { i, row ->
            for (key in row) {
                var down = false
                for (n in 0 until touches.size()) if (touches.valueAt(n).key === key) down = true
                box.set(key.box)
                box.inset(2.5f * dp, 4 * dp)
                paint.color = when {
                    down -> 0xFF2F4E7A.toInt()
                    key.act == Act.SHIFT && shift > 0 -> 0xFF419CFF.toInt()
                    i == 0 -> 0
                    key.act == Act.TEXT || key.act == Act.SPACE -> 0xFF23242B.toInt()
                    else -> 0xFF16171C.toInt()
                }
                if (paint.color != 0) canvas.drawRoundRect(box, 8 * dp, 8 * dp, paint)
                if (key.act == Act.MIC) {
                    val r = box.height() * 0.62f
                    box.set(box.centerX() - r, box.centerY() - r, box.centerX() + r, box.centerY() + r)
                    paint.color = -1
                    canvas.drawBitmap(icon, null, box, paint)
                    continue
                }
                val text = if (shift > 0 && !persian && !symbols && key.act == Act.TEXT) key.label.uppercase() else key.label
                paint.color = if (key.act == Act.SPACE) 0xFF8E9198.toInt() else -1
                paint.textAlign = Paint.Align.CENTER
                paint.textSize = (if (text.length > 2) 13 else 22) * dp
                canvas.drawText(text, box.centerX(), box.centerY() - (paint.ascent() + paint.descent()) / 2, paint)
                if (key.alt.isNotEmpty()) {
                    paint.color = 0xFF6D7078.toInt()
                    paint.textSize = 10 * dp
                    canvas.drawText(key.alt, box.right - 7 * dp, box.top + 12 * dp, paint)
                }
            }
        }
    }

    private fun tap() {
        if (haptics) performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
    }

    private fun commit(key: Key) {
        when (key.act) {
            Act.SHIFT -> {
                val now = System.currentTimeMillis()
                shift = if (shift == 1 && now - shiftedAt < 350) 2 else if (shift == 0) 1 else 0
                shiftedAt = now
            }
            Act.SYMBOLS -> { symbols = !symbols; build() }
            Act.LANGUAGE -> {
                persian = !persian
                symbols = false
                shift = 0
                Models.prefs(context).edit().putBoolean("persian", persian).apply()
                build()
            }
            Act.TEXT -> {
                send(Act.TEXT, if (shift > 0 && !persian && !symbols) key.out.uppercase() else key.out)
                if (shift == 1) shift = 0
            }
            else -> send(key.act, "")
        }
        invalidate()
    }

    private fun press(id: Int, x: Float, y: Float) {
        val key = rows.flatten().firstOrNull { it.box.contains(x, y) } ?: return
        // fast typing overlaps fingers: the earlier key goes in first
        for (n in 0 until touches.size()) {
            val t = touches.valueAt(n)
            if (!t.done && (t.key.act == Act.TEXT || t.key.act == Act.SPACE)) { t.done = true; commit(t.key) }
        }
        val touch = Touch(key, x)
        touches.put(id, touch)
        tap()
        if (key.act in listOf(Act.DELETE, Act.LEFT, Act.UP, Act.DOWN, Act.RIGHT)) {
            touch.done = true
            commit(key)
            val again = object : Runnable {
                override fun run() {
                    if (touches.get(id) !== touch) return
                    commit(key)
                    postDelayed(this, 50)
                }
            }
            touch.task = again
            postDelayed(again, 400)
        } else if (key.alt.isNotEmpty()) {
            val long = Runnable {
                if (!touch.done) {
                    touch.done = true
                    tap()
                    send(Act.TEXT, key.alt)
                }
            }
            touch.task = long
            postDelayed(long, 350)
        }
        invalidate()
    }

    /** Sliding along the space bar moves the cursor. */
    private fun slide(id: Int, x: Float) {
        val t = touches.get(id) ?: return
        if (t.key.act != Act.SPACE) return
        while (kotlin.math.abs(x - t.x) > 12 * dp) {
            val right = x > t.x
            t.x += if (right) 12 * dp else -12 * dp
            t.done = true
            send(if (right) Act.RIGHT else Act.LEFT, "")
        }
    }

    private fun lift(id: Int) {
        val t = touches.get(id) ?: return
        t.task?.let { removeCallbacks(it) }
        touches.remove(id)
        if (!t.done) commit(t.key)
        invalidate()
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        val i = e.actionIndex
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> press(e.getPointerId(i), e.getX(i), e.getY(i))
            MotionEvent.ACTION_MOVE -> for (n in 0 until e.pointerCount) slide(e.getPointerId(n), e.getX(n))
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> lift(e.getPointerId(i))
            MotionEvent.ACTION_CANCEL -> {
                for (n in 0 until touches.size()) touches.valueAt(n).task?.let { removeCallbacks(it) }
                touches.clear()
                invalidate()
            }
        }
        return true
    }
}
