package io.github.evilenor.dictagram

import android.annotation.SuppressLint
import android.content.Context
import android.content.res.Configuration
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.RectF
import android.media.AudioManager
import android.os.Build
import android.os.SystemClock
import android.os.VibrationEffect
import android.os.Vibrator
import android.util.Log
import android.util.SparseArray
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.accessibility.AccessibilityNodeProvider
import java.util.Locale
import kotlin.math.abs
import kotlin.math.hypot

/** The keyboard's colors. Dark like the dictation panel by default; light and "as the phone" can be chosen. */
class Theme(context: Context) {
    val dark = when (Models.prefs(context).getString("theme", "dark")) {
        "light" -> false
        "phone" -> context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK !=
            Configuration.UI_MODE_NIGHT_NO
        else -> true
    }
    private fun pick(night: Long, day: Long) = (if (dark) night else day).toInt()
    // dark is true black with neutral keys: a blue cast on black reads as grey haze
    val back = pick(0xFF000000, 0xFFE8EAED)
    val key = pick(0xFF1B1B1E, 0xFFFFFFFF)
    /** shift, delete, 123, emoji, enter */
    val special = pick(0xFF101012, 0xFFD3D7DE)
    /** the line of depth under a key */
    val edge = pick(0xFF000000, 0xFFB4B9C2)
    val pressed = pick(0xFF3C3C42, 0xFFC1C6CF)
    val bubble = pick(0xFF303035, 0xFFFFFFFF)
    val bar = pick(0xFF000000, 0xFFF4F5F7)
    val text = pick(0xFFF5F5F7, 0xFF17181A)
    val faint = pick(0xFF85858C, 0xFF767A82)
    /** what is on, chosen or being drawn: white on black, blue on white */
    val accent = pick(0xFFFFFFFF, 0xFF3D8BFD)
    /** the one key that calls for a tap: send, search, go, done */
    val call = 0xFF3D8BFD.toInt()
}

/** A bare combining mark is drawn on something, so it can be seen: Arabic's on a stroke, the others on a circle. */
private fun plain(text: String) =
    if (text.isNotEmpty() && Suggest.mark(text[0])) (if (text[0] in '\u0600'..'\u06ff') "\u0640" else "\u25cc") + text
    else text

/**
 * The keys, drawn on one canvas: toolbar, letters or symbols, and the arrow row.
 * Sizes are those of SwiftKey on a 411 dp wide phone (docs/android/05).
 * A frame is drawn only when something changes, and animations end by themselves (docs/android/06).
 */
class KeyboardView(context: Context, private val send: (Act, String) -> Unit) : View(context) {
    /** SIDE is the free strip beside the keys when they are moved aside for one hand. */
    private enum class Zone { BAR, KEYS, ARROWS, SIDE }

    /** A key on the screen. Its texts are made once, not in every frame. */
    private class Cell(val key: Key, val zone: Zone, board: Board) {
        val box = RectF()
        val label = plain(key.label)
        /** what shift makes of the key: its capital, or in a script without capitals its second letter */
        val upper = plain(if (board.cased) key.label.uppercase(board.locale) else key.up.ifEmpty { key.label })
        val hint = plain(key.hint)
        val hintUpper = plain(
            if (board.cased) key.hint.uppercase(board.locale) else if (key.up.isEmpty()) key.hint else key.label)
        val choices = key.more.map { plain(it) }
        val choicesUpper = if (board.cased) key.more.map { plain(it.uppercase(board.locale)) } else choices
        var down = 0L
        var up = 0L
        /** shift was on when the key went down */
        var big = false
    }

    private class Touch(val cell: Cell, val x0: Float, val y0: Float) {
        var x = x0
        var done = false
        var cursor = false
        var at = x0 // where the cursor last stepped
        var choice = -1 // picked entry of the long-press popup
        var words = 0
        var repeats = 0
        var task: Runnable? = null
    }

    private val dp = resources.displayMetrics.density
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val icons = Icons()
    private val logo = BitmapFactory.decodeResource(resources, R.drawable.icon)
    private val touches = SparseArray<Touch>()
    private val audio = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    @Suppress("DEPRECATION")
    private val vibrator = context.getSystemService(Context.VIBRATOR_SERVICE) as Vibrator
    private val spoken = Spoken(this, ::parts)
    private val box = RectF()
    private val bubble = RectF()
    /** keys under a finger or still fading, newest last */
    private val live = ArrayList<Cell>(8)
    private var theme = Theme(context)
    private var rows = emptyList<Pair<Zone, List<Cell>>>()
    /** one-handed: -1 the keys are on the left, 1 on the right, 0 they fill the width */
    private var side = 0
    /** the keyboard left the bottom edge: narrower, a little lower, and no one-handed side */
    private var floating = false
    /** the two buttons beside the keys: to the other side, and back to full width */
    private var hands = emptyList<Cell>()
    /** the languages chosen in settings, and the one being typed */
    private var boards = chosen()
    private var board = current()
    private var symbols = false
    private var page = 0
    private var shift = 0 // off, once, locked
    private var shiftedAt = 0L
    private var numbers = false
    private var arrows = true
    private var popups = true
    private var haptics = true
    private var sound = false
    /** how long one key press buzzes; 0 leaves it to the phone */
    private var buzz = 0L
    private var loudness = 0.5f
    private var signs = true
    private var motion = true
    private var autoCaps = true
    private var high = 1f
    private var hold = HOLD

    // animation: the frame's time, whether another frame is wanted, a sliding layout, the trackpad fade
    private var now = 0L
    private var busy = false
    private var slideX = 0f
    private var slideY = 0f
    private var slideAt = 0L
    private var tracking = false
    private var trackAt = 0L

    /** words offered in place of the toolbar */
    private var offered = emptyList<String>()
    /** the person asked for the toolbar while words were offered */
    private var tools = false
    /** text just copied: it takes the toolbar's place while no word is offered */
    var copied = ""
        set(value) {
            if (value == field) return
            field = value
            tools = false
            rebar()
        }
    /** the pinned text whose shortcut was just typed; [suggest] draws the row when it changes */
    private var cut = ""
    /** the language being typed changed */
    var switched: () -> Unit = {}
    val typing: Board get() = board

    /** a swiped word: the finger's way, to be read by whoever holds the word lists */
    var glided: (Stroke) -> Unit = {}
    private var swipes = true
    /** the finger that is drawing a word, and the way it has gone: places and times */
    private var swiping: Touch? = null
    private var wayX = FloatArray(256)
    private var wayY = FloatArray(256)
    private var wayAt = LongArray(256)
    private var way = 0
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val stretch = Path()

    /** the icon of the enter key, from the text field */
    var enter = "enter"
        set(value) { field = value; invalidate() }
    /** password field: no key popups, and no key is read aloud to the room */
    var secret = false
        set(value) {
            if (value == field) return
            field = value
            spoken.changed()
            if (value && !ears()) say("Connect headphones to hear password keys")
        }

    init {
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
        reload()
    }

    fun reload() {
        val prefs = Models.prefs(context)
        numbers = prefs.getBoolean("numbers", false)
        arrows = prefs.getBoolean("arrows", true)
        popups = prefs.getBoolean("popups", true)
        swipes = prefs.getBoolean("swipe", true)
        haptics = prefs.getBoolean("haptics", true)
        sound = prefs.getBoolean("sound", false)
        buzz = when (prefs.getString("vibration", "phone")) { "light" -> 10L; "medium" -> 22L; "strong" -> 40L; else -> 0L }
        loudness = when (prefs.getString("keyVolume", "medium")) { "quiet" -> 0.2f; "loud" -> 1f; else -> 0.5f }
        signs = prefs.getBoolean("keyHints", true)
        autoCaps = prefs.getBoolean("autoCaps", true)
        high = when (prefs.getString("keyHeight", "normal")) { "small" -> 0.88f; "tall" -> 1.13f; else -> 1f }
        hold = prefs.getString("longPress", null)?.toLongOrNull() ?: HOLD
        floating = prefs.getBoolean("floating", false)
        side = if (floating) 0 else sideOf(prefs.getString("oneHand", null))
        boards = chosen()
        board = current()
        motion = Motion.on(context)
        theme = Theme(context)
        symbols = false
        page = 0
        shift = 0
        offered = emptyList()
        cut = ""
        tools = false
        build()
    }

    private fun sideOf(name: String?) = when (name) { "left" -> -1; "right" -> 1; else -> 0 }

    /** Moves the keys to the side chosen in settings; nothing else about the keyboard changes. */
    fun dock() {
        val to = if (floating) 0 else sideOf(Models.prefs(context).getString("oneHand", null))
        if (to == side) return
        val was = side
        side = to
        build()
        slide((was - side) * width * 0.1f, 0f) // the keys travel to where they now are
    }

    private fun hand(to: String) {
        val edit = Models.prefs(context).edit().putString("oneHand", to)
        // the side the keys were on is where the toolbar's button puts them next time
        if (side != 0) edit.putString("oneHandSide", if (side < 0) "left" else "right")
        edit.apply()
        dock()
    }

    private fun afloat(on: Boolean) = Models.prefs(context).edit().putBoolean("floating", on).apply()

    private fun chosen() = Layouts.chosen(Models.prefs(context).getString("boards", "en,fa") ?: "en,fa")

    private fun current(): Board {
        val prefs = Models.prefs(context)
        // before there were more than two, only "persian" was kept
        val code = prefs.getString("board", null) ?: if (prefs.getBoolean("persian", false)) "fa" else "en"
        return boards.firstOrNull { it.code == code } ?: boards[0]
    }

    /** the language [step] places along from this one */
    private fun beside(step: Int) = boards[(boards.indexOf(board) + step + boards.size) % boards.size]

    fun autoShift(on: Boolean) {
        if (shift == 2 || board.rtl || !board.cased || symbols) return
        val next = if (on && autoCaps) 1 else 0
        if (next != shift) {
            shift = next
            invalidate()
            spoken.changed()
        }
    }

    private fun cells(zone: Zone, keys: List<Key>) = zone to keys.map { Cell(it, zone, board) }

    /** the words for what is being typed, or the toolbar */
    private fun bar(): List<Key> {
        // a shortcut's text takes the row, marked as coming from the clipboard
        if (cut.isNotEmpty() && !tools) return listOf(Key("right", Act.TOOLS, 0.8f),
            Key(cut.trim().take(60).replace('\n', ' '), Act.SUGGEST, 6.9f, out = cut), Key("logo", Act.MIC))
        if (offered.isEmpty() && !tools && copied.isNotEmpty()) {
            val line = copied.trim().take(60).replace('\n', ' ')
            return listOf(Key("right", Act.TOOLS, 0.8f), Key(line, Act.CLIP, 6.9f), Key("logo", Act.MIC))
        }
        // emoji has its key in the bottom row, so its place here goes to one-handed typing
        if (offered.isEmpty() || tools) return listOf(Key(if (floating) "expand" else "onehand", Act.HAND), Key("clipboard", Act.PASTE),
            Key("translate", Act.TRANSLATE), Key("logo", Act.MIC), Key("globe", Act.LANGUAGE), Key("gear", Act.SETTINGS))
        fun word(i: Int) = offered.getOrNull(i).let { if (it == null) Key("", Act.NONE, 2.3f) else Key(it, Act.SUGGEST, 2.3f) }
        // the likeliest word sits in the middle, the others beside it in reading order
        val sides = listOf(word(1), word(2)).let { if (board.rtl) it.reversed() else it }
        return listOf(Key("right", Act.TOOLS, 0.8f), sides[0], word(0), sides[1], Key("logo", Act.MIC))
    }

    /** Shows [words] above the keys, the likeliest first; none brings the toolbar back. [pinned] is a
     *  pinned text offered by its shortcut. */
    fun suggest(words: List<String>, pinned: String = "") {
        if (words == offered && pinned == cut) return
        offered = words
        cut = pinned
        tools = false
        rebar()
    }

    private fun rebar() {
        if (rows.isEmpty()) return
        live.removeAll { it.zone == Zone.BAR }
        rows = listOf(cells(Zone.BAR, bar())) + rows.drop(1)
        if (width > 0) place()
        invalidate()
        spoken.changed()
    }

    private fun build() {
        val letters = if (symbols) Layouts.symbols(page, board) else Layouts.rows(board)
        val list = mutableListOf(cells(Zone.BAR, bar()))
        if (numbers && !symbols) list.add(cells(Zone.KEYS, Layouts.digits(board)))
        letters.forEach { list.add(cells(Zone.KEYS, it)) }
        if (arrows) {
            // right-to-left layouts have the two side arrows the other way round
            val sides = listOf(Key("left", Act.LEFT), Key("right", Act.RIGHT))
            list.add(cells(Zone.ARROWS,
                listOf(Key("up", Act.UP), Key("down", Act.DOWN)) + if (board.rtl) sides.reversed() else sides))
        }
        rows = list
        hands = if (side == 0) emptyList() else {
            val other = if (side < 0) "right" else "left"
            listOf(Key(other, Act.HAND), Key("expand", Act.HAND, out = "off")).map { Cell(it, Zone.SIDE, board) }
        }
        live.clear()
        swiping = null
        way = 0
        if (measuredHeight != total()) requestLayout()
        if (width > 0) place()
        invalidate()
        spoken.changed()
    }

    private fun landscape() = resources.displayMetrics.widthPixels > resources.displayMetrics.heightPixels
    private fun tall(zone: Zone): Float = dp * when (zone) {
        Zone.BAR -> toolbarDp(context)
        Zone.KEYS -> (if (landscape()) 40f else 52f) * high * compact()
        Zone.ARROWS -> (if (landscape()) 32f else 44f) * compact()
        Zone.SIDE -> 0f // beside the rows, not under them
    }
    private fun compact() = if (floating && !landscape()) 0.92f else 1f
    private fun total(): Int = rows.sumOf { tall(it.first).toInt() }

    override fun onMeasure(widthSpec: Int, heightSpec: Int) =
        setMeasuredDimension(MeasureSpec.getSize(widthSpec), total())

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        place()
        // for the emulator test, which taps keys by their place on the screen
        post { val at = IntArray(2); getLocationOnScreen(at); Log.i("Dictagram", "keys top=${at[1]}") }
    }

    private fun place() {
        // one-handed, the keys take less than the width: never wider than a thumb can cross
        val span = if (side == 0) width.toFloat() else minOf(width * ONE_HAND, ONE_HAND_MAX * dp)
        val from = if (side > 0) width - span else 0f
        var y = 0f
        for ((zone, row) in rows) {
            val h = tall(zone)
            val sum = row.sumOf { it.key.weight.toDouble() }.toFloat()
            val unit = span / if (zone == Zone.KEYS) maxOf(sum, 10f) else sum
            var x = from + (span - sum * unit) / 2
            for (cell in row) {
                cell.box.set(x, y, x + cell.key.weight * unit, y + h)
                x += cell.key.weight * unit
            }
            y += h
        }
        val middle = if (side > 0) from / 2 else (span + width) / 2
        val top = tall(Zone.BAR)
        hands.forEachIndexed { i, cell ->
            val at = top + (y - top) * (i + 1) / 3
            cell.box.set(middle - 24 * dp, at - 24 * dp, middle + 24 * dp, at + 24 * dp)
        }
    }

    private fun touchOf(cell: Cell): Touch? {
        for (i in 0 until touches.size()) if (touches.valueAt(i).cell === cell) return touches.valueAt(i)
        return null
    }

    private fun shifted() = shift > 0 && !board.rtl && !symbols

    /** 1 while a finger is on the key, then fading to 0. A finger that is drawing a word holds no key down. */
    private fun heat(cell: Cell): Float {
        val on = touchOf(cell)
        if (on != null && on !== swiping) return 1f
        if (!motion || cell.up == 0L) return 0f
        val left = 1f - (now - cell.up) / FADE
        if (left <= 0f) return 0f
        busy = true
        return left
    }

    /** Letters fade while the space bar is moving the cursor, as on a trackpad. */
    private fun ink(): Float {
        val t = if (motion) (now - trackAt) / 140f else 1f
        if (t >= 1f) return if (tracking) FADED else 1f
        busy = true
        return if (tracking) 1f - (1f - FADED) * t else FADED + (1f - FADED) * t
    }

    private fun track(on: Boolean) {
        if (tracking == on) return
        tracking = on
        trackAt = SystemClock.uptimeMillis()
        invalidate()
    }

    private fun slide(x: Float, y: Float) {
        slideX = x
        slideY = y
        slideAt = SystemClock.uptimeMillis()
    }

    private fun fade(color: Int, by: Float) =
        if (by >= 1f) color else (color and 0x00FFFFFF) or ((by.coerceAtLeast(0f) * 255).toInt() shl 24)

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
        now = SystemClock.uptimeMillis()
        busy = false
        canvas.drawColor(theme.back)
        val ease = if (motion) Motion.out((now - slideAt) / 170f) else 1f
        if (ease < 1f) busy = true
        val ink = ink()
        for ((zone, row) in rows) {
            if (zone == Zone.BAR) {
                paint.color = theme.bar
                canvas.drawRect(0f, row[0].box.top, width.toFloat(), row[0].box.bottom, paint)
            }
            val moving = zone == Zone.KEYS && ease < 1f
            if (moving) {
                canvas.save()
                canvas.translate(slideX * (1f - ease), slideY * (1f - ease))
            }
            for (cell in row) draw(canvas, cell, if (zone == Zone.KEYS) ink else 1f)
            if (moving) canvas.restore()
        }
        for (cell in hands) draw(canvas, cell, 1f)
        trail(canvas)
        var i = 0
        while (i < live.size) {
            val cell = live[i]
            val heat = heat(cell)
            if (heat <= 0f) live.removeAt(i) else {
                popup(canvas, cell, heat)
                i++
            }
        }
        if (busy) postInvalidateOnAnimation()
    }

    /**
     * The last stretch of a swipe, thick under the finger and thinning out behind it. It is drawn in a few paths
     * of one strength each, so that the see-through color does not pile up into beads.
     */
    private fun trail(c: Canvas) {
        // without animations the line goes the moment the finger lifts
        if (!motion && swiping == null) way = 0
        if (way < 2) return
        var end = way - 1
        var drawn = false
        for (part in 0 until PARTS) {
            stretch.rewind()
            stretch.moveTo(wayX[end], wayY[end])
            var i = end
            // without animations the whole way stays as long as the finger is down
            while (i > 0 && (!motion || now - wayAt[i - 1] < TRAIL * (part + 1) / PARTS)) {
                i--
                stretch.lineTo(wayX[i], wayY[i])
            }
            if (i == end) continue
            val strength = 1f - part.toFloat() / PARTS
            line.color = fade(theme.accent, 0.8f * strength)
            line.strokeWidth = (2f + 7f * strength) * dp
            c.drawPath(stretch, line)
            drawn = true
            end = i
        }
        if (swiping != null) {
            paint.color = theme.accent
            c.drawCircle(wayX[way - 1], wayY[way - 1], 5 * dp, paint)
            busy = true
        } else if (drawn && motion) busy = true
        else way = 0
    }

    private fun draw(c: Canvas, cell: Cell, ink: Float) {
        val key = cell.key
        val x = cell.box.centerX()
        val y = cell.box.centerY()
        val heat = heat(cell)
        if (cell.zone == Zone.SIDE) {
            paint.color = Motion.mix(theme.special, theme.pressed, heat)
            c.drawCircle(x, y, (22 - 2 * heat) * dp, paint)
            return icons.draw(c, key.label, x, y, 22 * dp, theme.text)
        }
        if (cell.zone == Zone.ARROWS) {
            return icons.draw(c, key.label, x, y, (22 - 3 * heat) * dp, Motion.mix(theme.text, theme.accent, heat))
        }
        if (cell.zone == Zone.BAR) {
            if (key.act == Act.SUGGEST || key.act == Act.CLIP || key.act == Act.NONE) return word(c, cell, heat)
            if (heat > 0f) {
                paint.color = fade(theme.pressed, heat)
                c.drawCircle(x, y, (15 + 5 * heat) * dp, paint)
            }
            if (key.act == Act.MIC) {
                val r = (15 - 2 * heat) * dp
                box.set(x - r, y - r, x + r, y + r)
                paint.color = -1
                c.drawBitmap(logo, null, box, paint)
            } else {
                // the tools sit quieter than the letters: thinner lines, a softer shade, full light only when on
                val on = key.act == Act.HAND && side != 0
                icons.weight = 1.6f
                icons.draw(c, key.label, x, y, 22 * dp,
                    if (on) theme.accent else Motion.mix(theme.faint, theme.text, 0.6f + 0.4f * heat))
                icons.weight = Icons.WEIGHT
            }
            return
        }
        box.set(cell.box)
        box.inset(1.7f * dp, 2.5f * dp)
        if (key.act == Act.SHIFT) box.right -= 8 * dp
        if (key.act == Act.DELETE && key.weight > 1f) box.left += 8 * dp
        // the key gives way under the finger
        box.inset(box.width() * 0.035f * heat, box.height() * 0.035f * heat)
        // send, search, go and done stand out in the accent color
        val call = key.act == Act.ENTER && enter != "enter"
        val fill = if (call) theme.call else if (key.act == Act.TEXT || key.act == Act.SPACE) theme.key
        else theme.special
        // a one-dp edge gives depth at a fraction of the cost of a shadow
        paint.color = theme.edge
        box.offset(0f, dp)
        c.drawRoundRect(box, 7 * dp, 7 * dp, paint)
        box.offset(0f, -dp)
        paint.color = Motion.mix(fill, theme.pressed, heat)
        c.drawRoundRect(box, 7 * dp, 7 * dp, paint)
        val cx = box.centerX()
        val cy = box.centerY()
        val color = fade(theme.text, ink)
        val soft = fade(theme.faint, ink)
        when (key.act) {
            Act.SHIFT -> icons.draw(c, if (shift == 2) "lock" else "shift", cx, cy, 24 * dp,
                if (shift > 0) fade(theme.accent, ink) else color, shift > 0)
            Act.DELETE -> icons.draw(c, "delete", cx, cy, 24 * dp, color)
            Act.ENTER -> icons.draw(c, enter, cx, cy, 24 * dp, if (call) fade(-1, ink) else color)
            Act.EMOJI -> icons.draw(c, "emoji", cx, cy, 24 * dp, color)
            Act.SYMBOLS, Act.PAGE -> middle(c, cell.label, cx, cy, 18f, color)
            Act.SPACE -> if (key.label == "space") middle(c, "␣", cx, cy, 22f, soft) else space(c, cell, ink)
            else -> {
                val text = if (shifted() && (key.label.length == 1 || !board.cased)) cell.upper else cell.label
                val arabic = text[0] in '\u0600'..'\u06ff'
                // twelve keys in a row leave less room for each letter; marks above and below need room too
                var size = (if (arabic) 24f else if (!board.cased) 23f else 26f) - if (box.width() < 29 * dp) 4 else 0
                if (key.hint == Layouts.MIC_HINT) icons.draw(c, "mic", cx, box.top + 11 * dp, 13 * dp, soft)
                else if (key.hint.isNotEmpty() && signs) {
                    val hint = if (shifted() && (key.hint.length == 1 || !board.cased)) cell.hintUpper else cell.hint
                    write(c, hint, cx, box.top + 14 * dp, 12f, soft)
                }
                // the half space has no letter to show: it gets a mark, not its code name
                if (key.label == "zwnj") return icons.draw(c, "zwnj", cx, cy + 4 * dp, 22 * dp, color)
                // a cluster of several signs is drawn smaller, to stay inside its key
                paint.textSize = size * dp
                val wide = paint.measureText(text)
                if (wide > box.width() - 4 * dp) size *= (box.width() - 4 * dp) / wide
                if (key.hint.isEmpty() || (!signs && key.hint != Layouts.MIC_HINT)) middle(c, text, cx, cy, size, color)
                // letters sit low in the key, under the hint
                else write(c, text, cx, box.bottom - (if (arabic || !board.cased) 12 else 8) * dp, size, color)
            }
        }
    }

    /** One offered word: the likeliest in full color, thin lines between them. */
    private fun word(c: Canvas, cell: Cell, heat: Float) {
        val key = cell.key
        paint.color = fade(theme.faint, 0.35f)
        c.drawRect(cell.box.left, cell.box.top + 11 * dp, cell.box.left + dp, cell.box.bottom - 11 * dp, paint)
        if (key.act != Act.SUGGEST && key.act != Act.CLIP) return
        val clip = key.act == Act.CLIP || cut.isNotEmpty() && key.out == cut
        if (heat > 0f) {
            paint.color = fade(theme.pressed, heat)
            box.set(cell.box)
            box.inset(2 * dp, 5 * dp)
            c.drawRoundRect(box, 8 * dp, 8 * dp, paint)
        }
        var text = key.label
        paint.textSize = 17 * dp
        // a copied text has the clipboard's mark before it
        val mark = if (clip) 30 * dp else 0f
        val room = cell.box.width() - 10 * dp - mark
        if (paint.measureText(text) > room) {
            var n = text.length
            while (n > 1 && paint.measureText(text, 0, n) + paint.measureText("\u2026") > room) n--
            text = text.substring(0, n) + "\u2026"
        }
        val first = clip || offered.firstOrNull() == key.label
        if (clip) {
            val start = cell.box.centerX() - (paint.measureText(text) + mark) / 2
            icons.draw(c, "clipboard", start + 10 * dp, cell.box.centerY(), 19 * dp, theme.accent)
        }
        middle(c, text, cell.box.centerX() + mark / 2, cell.box.centerY(), 17f,
            if (first) theme.text else Motion.mix(theme.faint, theme.text, 0.5f))
    }

    /** The language's name follows a swiping finger, and the other one comes in behind it. */
    private fun space(c: Canvas, cell: Cell, ink: Float) {
        val t = touchOf(cell)
        val limit = box.width() * 0.45f
        val dx = if (t == null || t.cursor) 0f else (t.x - t.x0).coerceIn(-limit, limit)
        val cx = box.centerX()
        val cy = box.centerY()
        val soft = fade(theme.faint, ink)
        icons.draw(c, "left", box.left + 16 * dp, cy, 16 * dp, soft)
        icons.draw(c, "right", box.right - 16 * dp, cy, 16 * dp, soft)
        if (abs(dx) < 8 * dp) return middle(c, cell.label, cx, cy, 16f, soft)
        val part = abs(dx) / limit
        val gap = if (dx > 0) -limit * 1.3f else limit * 1.3f
        c.save()
        c.clipRect(box.left + 28 * dp, box.top, box.right - 28 * dp, box.bottom)
        middle(c, cell.label, cx + dx, cy, 16f, fade(theme.faint, 1f - part))
        middle(c, beside(if (dx > 0) 1 else -1).name, cx + dx + gap, cy, 16f, fade(theme.text, part))
        c.restore()
    }

    /** The bubble above a pressed key: the letter itself, or the choices of a long press. */
    private fun popup(c: Canvas, cell: Cell, heat: Float) {
        val key = cell.key
        if (secret || cell.zone != Zone.KEYS || key.act != Act.TEXT) return
        val t = touchOf(cell)
        val picking = t != null && t.choice >= 0
        if (!picking && (!popups || key.label.length != 1)) return
        val count = if (picking) key.more.size else 1
        area(cell, count, bubble)
        var scale = 1f
        if (motion) {
            val age = (now - cell.down) / 110f
            if (age < 1f) {
                scale = 0.6f + 0.4f * Motion.pop(age)
                busy = true
            }
        }
        c.save()
        c.scale(scale, scale, cell.box.centerX(), cell.box.top) // grows out of the key
        paint.color = fade(0xFF000000.toInt(), 0.3f * heat)
        bubble.offset(0f, 2 * dp)
        c.drawRoundRect(bubble, 10 * dp, 10 * dp, paint)
        bubble.offset(0f, -2 * dp)
        paint.color = fade(theme.bubble, heat)
        c.drawRoundRect(bubble, 10 * dp, 10 * dp, paint)
        val wide = bubble.width() / columns(count)
        for (i in 0 until count) {
            // the first choice is in the lowest row, nearest the finger
            val x = bubble.left + wide * (i % columns(count) + 0.5f)
            val bottom = bubble.bottom - 2 * dp - i / columns(count) * ROW * dp
            val chosen = picking && i == t?.choice
            if (chosen) {
                paint.color = theme.accent
                c.drawRoundRect(x - wide / 2 + 3 * dp, bottom - (ROW - 2) * dp, x + wide / 2 - 3 * dp,
                    bottom - 2 * dp, 8 * dp, 8 * dp, paint)
            }
            val label = when {
                !picking -> if (cell.big) cell.upper else cell.label
                shifted() -> cell.choicesUpper[i]
                else -> cell.choices[i]
            }
            middle(c, label, x, bottom - ROW / 2 * dp, 27f, fade(if (chosen) -1 else theme.text, heat))
        }
        c.restore()
    }

    /** the choices of a long press go in as many rows as the screen's width needs */
    private fun columns(count: Int) = minOf(count, maxOf(1, (width / (EACH * dp)).toInt()))

    private fun area(cell: Cell, count: Int, out: RectF) {
        val each = EACH * dp
        val columns = columns(count)
        val wide = maxOf(each * columns, cell.box.width() + 6 * dp)
        val first = if (columns == 1) wide / 2 else each / 2
        val left = (cell.box.centerX() - first).coerceIn(0f, maxOf(0f, width - wide))
        val tall = (4 + ROW * ((count + columns - 1) / columns)) * dp
        val top = maxOf(0f, cell.box.top + 2 * dp - tall)
        out.set(left, top, left + wide, top + tall)
    }

    private fun feedback(key: Key) {
        if (haptics) if (buzz == 0L) performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP) else buzz(buzz)
        if (sound) audio.playSoundEffect(when (key.act) {
            Act.SPACE -> AudioManager.FX_KEYPRESS_SPACEBAR
            Act.DELETE -> AudioManager.FX_KEYPRESS_DELETE
            Act.ENTER -> AudioManager.FX_KEYPRESS_RETURN
            else -> AudioManager.FX_KEYPRESS_STANDARD
        }, loudness)
    }

    /** A press of the chosen length, for those who find the phone's own too weak or too strong. */
    private fun buzz(long: Long) {
        if (Build.VERSION.SDK_INT >= 26) vibrator.vibrate(VibrationEffect.createOneShot(long, VibrationEffect.DEFAULT_AMPLITUDE))
        else @Suppress("DEPRECATION") vibrator.vibrate(long)
    }

    /** A light tick for each step of the cursor or of a word selection. */
    private fun tick() {
        if (haptics) performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
    }

    /** [text] is what [key] writes, or one of the letters behind its long press. */
    private fun type(key: Key, text: String) {
        send(Act.TEXT, written(key, text))
        if (shift == 1) {
            shift = 0
            spoken.changed()
        }
    }

    /** what shift makes of a text of [key] */
    private fun written(key: Key, text: String) = when {
        !shifted() -> text
        board.cased -> text.uppercase(board.locale)
        text == key.out && key.up.isNotEmpty() -> key.up
        else -> text
    }

    /** [from] is the side the finger went to: the new layout follows it in. */
    private fun switchLanguage(from: Int) {
        // with one language, the globe offers the phone's other keyboards
        if (boards.size < 2) return send(Act.LANGUAGE, "")
        board = beside(from)
        symbols = false
        shift = 0
        Models.prefs(context).edit().putString("board", board.code).apply()
        offered = emptyList()
        cut = ""
        build()
        slide(-from * width * 0.22f, 0f)
        switched()
        say(board.name)
    }

    private fun commit(key: Key) {
        when (key.act) {
            Act.SHIFT -> {
                val time = System.currentTimeMillis()
                shift = if (shift == 1 && time - shiftedAt < 350) 2 else if (shift == 0) 1 else 0
                shiftedAt = time
                spoken.changed()
                say(when (shift) { 2 -> "Caps lock on"; 1 -> "Shift on"; else -> "Shift off" })
            }
            Act.SYMBOLS -> {
                symbols = !symbols
                page = 0
                build()
                slide(0f, 14 * dp)
                say(if (symbols) "Numbers and symbols" else "Letters")
            }
            Act.PAGE -> {
                page = 1 - page
                build()
                slide(0f, 14 * dp)
                say(if (page == 0) "Numbers and symbols" else "More symbols")
            }
            Act.LANGUAGE -> switchLanguage(1)
            Act.HAND -> if (floating) afloat(false) else hand(when {
                key.label != "onehand" -> key.out
                side != 0 -> "off"
                else -> Models.prefs(context).getString("oneHandSide", null) ?: "right"
            })
            Act.TEXT -> type(key, key.out)
            Act.SUGGEST -> send(Act.SUGGEST, key.out)
            Act.TOOLS -> { tools = true; rebar() }
            Act.NONE -> {}
            else -> send(key.act, "")
        }
        invalidate()
    }

    private fun at(x: Float, y: Float): Cell? {
        for (cell in hands) if (cell.box.contains(x, y)) return cell
        for ((_, row) in rows) for (cell in row) if (cell.box.contains(x, y)) return cell
        return null
    }

    private fun press(id: Int, x: Float, y: Float) {
        val cell = at(x, y) ?: return
        // a word being drawn ends where a second finger comes down
        swiping?.let { finish(it) }
        // fast typing overlaps fingers: the earlier key goes in first
        for (i in 0 until touches.size()) {
            val t = touches.valueAt(i)
            val act = t.cell.key.act
            if (t.done || t.cursor || (act != Act.TEXT && act != Act.SPACE)) continue
            t.done = true
            if (t.choice >= 0) type(t.cell.key, t.cell.key.more[t.choice]) else commit(t.cell.key)
            t.choice = -1
        }
        val key = cell.key
        val touch = Touch(cell, x, y)
        touches.put(id, touch)
        cell.down = SystemClock.uptimeMillis()
        cell.up = 0L
        cell.big = shifted()
        live.remove(cell)
        live.add(cell)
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
            Act.SPACE -> later(touch, 300) { touch.cursor = true; feedback(key); track(true) }
            else -> if (key.hint == Layouts.MIC_HINT) {
                later(touch, hold) { touch.done = true; feedback(key); send(Act.MIC, "") }
            } else if (key.label == "onehand") {
                later(touch, hold) { touch.done = true; feedback(key); afloat(true) }
            } else if (key.more.isNotEmpty()) {
                later(touch, hold) { touch.choice = 0; feedback(key) }
            }
        }
        invalidate()
    }

    private fun later(touch: Touch, after: Long, run: () -> Unit) {
        val task = Runnable { if (!touch.done) { run(); invalidate() } }
        touch.task = task
        postDelayed(task, after)
    }

    private fun trace(x: Float, y: Float) {
        if (way > 0 && abs(x - wayX[way - 1]) + abs(y - wayY[way - 1]) < 2 * dp) return
        if (way == wayX.size) {
            wayX = wayX.copyOf(way * 2)
            wayY = wayY.copyOf(way * 2)
            wayAt = wayAt.copyOf(way * 2)
        }
        wayX[way] = x
        wayY[way] = y
        wayAt[way] = SystemClock.uptimeMillis()
        way++
        invalidate()
    }

    /** A finger that left its letter for another one is drawing a word: the key it began on is not typed. */
    private fun swipe(t: Touch, x: Float, y: Float): Boolean {
        // no word list, no words to read a stroke as; Korean's jamo are not the syllables its list holds
        if (board.code == "ko" || board.code !in Dictionaries.all) return false
        if (!swipes || secret || symbols || t.done || t.choice >= 0 || touches.size() != 1 || !Glide.letter(t.cell.key) ||
            t.cell.zone != Zone.KEYS || hypot(x - t.x0, y - t.y0) < t.cell.box.width() * 0.7f) return false
        val here = at(x, y) ?: return false
        if (here === t.cell || here.zone != Zone.KEYS || !Glide.letter(here.key)) return false
        t.task?.let { removeCallbacks(it) }
        t.done = true
        swiping = t
        live.remove(t.cell)
        way = 0
        trace(t.x0, t.y0)
        trace(x, y)
        return true
    }

    private fun finish(t: Touch) {
        swiping = null
        var long = 0f
        for (i in 1 until way) long += hypot(wayX[i] - wayX[i - 1], wayY[i] - wayY[i - 1])
        // a tap that slid a little is still a tap
        if (long < t.cell.box.width() * 1.2f) {
            way = 0
            return commit(t.cell.key)
        }
        val letters = rows.filter { it.first == Zone.KEYS }.flatMap { it.second }.filter { Glide.letter(it.key) }
        val spots = letters.map { Spot(Glide.letters(it.key), it.box.centerX(), it.box.centerY()) }
        val wide = letters.map { it.box.width() }.sorted()[letters.size / 2]
        val drawnWith = if (shifted() && board.cased) shift else 0
        if (shift == 1) shift = 0
        glided(Stroke(Glide(spots, wide), wayX.copyOf(way), wayY.copyOf(way), drawnWith))
        invalidate()
    }

    private fun move(id: Int, x: Float, y: Float) {
        val t = touches.get(id) ?: return
        if (t === swiping) return trace(x, y)
        val moved = abs(x - t.x) >= 1f
        t.x = x
        val act = t.cell.key.act
        if (act == Act.SPACE) {
            if (t.cursor) {
                while (abs(x - t.at) > 10 * dp) {
                    val right = x > t.at
                    t.at += if (right) 10 * dp else -10 * dp
                    send(if (right) Act.RIGHT else Act.LEFT, "")
                    tick()
                }
            } else {
                if (abs(x - t.x0) > 24 * dp) t.task?.let { removeCallbacks(it) } // a swipe, not a hold
                if (moved) invalidate()
            }
        } else if (act == Act.DELETE) {
            // sliding left from delete selects whole words; they go when the finger lifts
            val words = maxOf(0, ((t.x0 - x) / (28 * dp)).toInt())
            if (words != t.words) {
                t.task?.let { removeCallbacks(it) }
                t.words = words
                send(Act.SELECT_WORDS, words.toString())
                tick()
            }
        } else if (t.choice >= 0 && (abs(x - t.x0) > 8 * dp ||
                t.cell.key.more.size > columns(t.cell.key.more.size) && abs(y - t.y0) > 8 * dp)) {
            val count = t.cell.key.more.size
            area(t.cell, count, bubble)
            val columns = columns(count)
            val column = ((x - bubble.left) / (bubble.width() / columns)).toInt().coerceIn(0, columns - 1)
            // a higher row is reached by sliding up, about half a key for each
            val row = ((t.y0 - y) / (30 * dp)).toInt().coerceIn(0, (count - 1) / columns)
            val choice = minOf(count - 1, row * columns + column)
            if (choice != t.choice) {
                t.choice = choice
                tick()
                invalidate()
            }
        } else swipe(t, x, y)
    }

    private fun lift(id: Int, x: Float, y: Float) {
        val t = touches.get(id) ?: return
        t.task?.let { removeCallbacks(it) }
        if (t === swiping) {
            trace(x, y)
            touches.remove(id)
            t.cell.up = 0L
            return finish(t)
        }
        touches.remove(id)
        t.cell.up = SystemClock.uptimeMillis()
        if (t.cursor) track(false)
        val key = t.cell.key
        when {
            key.act == Act.DELETE -> if (t.words > 0) send(Act.DELETE_SELECTED, "")
            t.done || t.cursor -> {}
            t.choice >= 0 -> type(key, key.more[t.choice])
            key.act == Act.SPACE && abs(x - t.x0) > 40 * dp -> switchLanguage(if (x > t.x0) 1 else -1)
            else -> commit(key)
        }
        invalidate()
    }

    private fun cancel() {
        for (i in 0 until touches.size()) touches.valueAt(i).task?.let { removeCallbacks(it) }
        touches.clear()
        live.clear()
        swiping = null
        way = 0
        tracking = false
        invalidate()
    }

    override fun onDetachedFromWindow() {
        cancel()
        super.onDetachedFromWindow()
    }

    override fun getAccessibilityNodeProvider(): AccessibilityNodeProvider = spoken

    override fun onHoverEvent(e: MotionEvent): Boolean {
        if (!spoken.on) return super.onHoverEvent(e)
        spoken.hover(e)
        return true
    }

    /** Only a change that was asked for is announced, never the words being typed. */
    private fun say(what: String) {
        if (spoken.on) announceForAccessibility(Tongue.tr(what))
    }

    @Suppress("DEPRECATION")
    private fun ears() = audio.isWiredHeadsetOn || audio.isBluetoothA2dpOn

    /** What TalkBack finds here. A key's id is its row and place, so the words above coming and going leave it alone. */
    private fun parts(): List<Part> {
        val all = ArrayList<Part>(48)
        rows.forEachIndexed { r, (_, row) ->
            row.forEachIndexed { i, cell -> if (cell.key.act != Act.NONE) all.add(part(r * 100 + i, cell)) }
        }
        hands.forEachIndexed { i, cell -> all.add(part(SIDE_ID + i, cell)) }
        return all
    }

    private fun part(id: Int, cell: Cell): Part {
        val key = cell.key
        val more = ArrayList<Pair<String, () -> Unit>>()
        var hold: (() -> Unit)? = null
        // what a finger does by sliding or holding is offered by name
        when {
            key.act == Act.DELETE -> {
                val word = {
                    send(Act.SELECT_WORDS, "1")
                    send(Act.DELETE_SELECTED, "")
                }
                hold = word
                more.add(Tongue.tr("Delete word") to word)
            }
            key.act == Act.SPACE -> {
                more.add(Tongue.tr("Cursor left") to { send(Act.LEFT, "") })
                more.add(Tongue.tr("Cursor right") to { send(Act.RIGHT, "") })
                if (boards.size > 1) {
                    more.add(Tongue.tr("Next language") to { switchLanguage(1) })
                    more.add(Tongue.tr("Previous language") to { switchLanguage(-1) })
                }
            }
            key.act == Act.SHIFT -> more.add(Tongue.tr("Caps lock") to {
                shift = 2
                invalidate()
                spoken.changed()
                say("Caps lock on")
            })
            key.label == "onehand" -> {
                val float = { afloat(true) }
                hold = float
                more.add(Tongue.tr("Floating keyboard") to float)
            }
            cell.zone == Zone.KEYS && key.act == Act.TEXT -> {
                if (key.hint == Layouts.MIC_HINT) {
                    val dictate = { send(Act.MIC, "") }
                    hold = dictate
                    more.add(Tongue.tr("Dictate") to dictate)
                }
                key.more.forEach { choice -> more.add(KeyNames.letter(written(key, choice)) to { type(key, choice) }) }
            }
        }
        val shown = when {
            !shifted() -> key.label
            !board.cased -> key.up.ifEmpty { key.label }
            key.label.length == 1 -> key.label.uppercase(board.locale)
            else -> key.label
        }
        val name = when {
            secret && key.act == Act.TEXT && !ears() -> Tongue.tr("Dot")
            // a copied password must not be read out
            secret && key.act == Act.CLIP -> Tongue.tr("Paste")
            else -> KeyNames.of(key.act, key.label, shown, board.name, shift, symbols, page, side, enter)
        }
        val at = Rect()
        cell.box.roundOut(at)
        return Part(id, at, name, typing = cell.zone == Zone.KEYS || cell.zone == Zone.ARROWS,
            click = {
                feedback(key)
                commit(key)
            }, hold = hold, more = more)
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        val i = e.actionIndex
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> press(e.getPointerId(i), e.getX(i), e.getY(i))
            MotionEvent.ACTION_MOVE -> for (n in 0 until e.pointerCount) {
                val id = e.getPointerId(n)
                // a fast finger reports several places at once: a drawn word needs all of them
                if (swiping != null && touches.get(id) === swiping)
                    for (h in 0 until e.historySize) trace(e.getHistoricalX(n, h), e.getHistoricalY(n, h))
                move(id, e.getX(n), e.getY(n))
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> lift(e.getPointerId(i), e.getX(i), e.getY(i))
            MotionEvent.ACTION_CANCEL -> cancel()
        }
        return true
    }

    private companion object {
        /** long press, as set on the owner's keyboard */
        const val HOLD = 450L
        /** the ids of the one-handed buttons for a screen reader, past any row's */
        const val SIDE_ID = 9000
        /** how long a released key glows, ms */
        const val FADE = 150f
        const val FADED = 0.15f
        /** one-handed: the share of the width the keys keep, and their widest, dp */
        const val ONE_HAND = 0.82f
        const val ONE_HAND_MAX = 360f
        /** how long the swipe's line stays behind the finger, ms */
        const val TRAIL = 320L
        const val PARTS = 4
        /** a choice of a long press, dp wide and high */
        const val EACH = 42
        const val ROW = 50
    }
}
