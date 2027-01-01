package io.github.evilenor.dictagram

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.text.TextUtils
import android.util.Log
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView

/**
 * Emoji search. It stands above the keys, and while it is there what they type is written here and not into
 * the app. A tapped result goes into the app, and the search stays for the next one.
 */
@SuppressLint("ViewConstructor")
class EmojiFind(
    context: Context,
    private val insert: (String) -> Unit,
    private val back: () -> Unit,
    /** false in password and incognito fields: the pick is not kept in the recent ones */
    private val remember: () -> Boolean,
) : LinearLayout(context) {

    private val dp = resources.displayMetrics.density
    private val icons = Icons()
    private var theme = Theme(context)
    private var board = Layouts.board("en")
    var query = ""
        private set
    private val hint = TextView(context)
    private val typed = TextView(context)

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        // what is typed gives way to the buttons beside it, in a floating keyboard's narrower row too
        val most = MeasureSpec.getSize(widthSpec) - (150 * resources.displayMetrics.density).toInt()
        if (most > 0) typed.maxWidth = most
        super.onMeasure(widthSpec, heightSpec)
    }
    private val before = View(context)
    private val after = View(context)
    private var wipe: View? = null
    private val row = LinearLayout(context)
    private val scroll = HorizontalScrollView(context)
    private val cells = ArrayList<TextView>()
    private val again = Runnable { show() }
    /** a language's words were read: the results may be different now */
    private val ready: () -> Unit = { if (visibility == View.VISIBLE) show() }

    init {
        orientation = VERTICAL
        scroll.isHorizontalScrollBarEnabled = false
        scroll.addView(row, LayoutParams.WRAP_CONTENT, LayoutParams.MATCH_PARENT)
    }

    private fun px(value: Int) = (value * dp).toInt()

    private fun round(color: Int, radius: Int) = GradientDrawable().apply {
        setColor(color)
        cornerRadius = radius * dp
    }

    private fun word(text: String, size: Float, color: Int) = TextView(context).apply {
        this.text = text
        textSize = size
        gravity = Gravity.CENTER
        setTextColor(color)
        maxLines = 1
    }

    /** Called each time the search opens; [typing] is the keyboard's language. */
    fun open(typing: Board) {
        query = ""
        board = typing
        build()
        show()
    }

    /** The keyboard was changed to another language under the search. */
    fun language(typing: Board) {
        if (typing.code == board.code) return
        board = typing
        build()
        show()
    }

    private fun build() {
        theme = Theme(context)
        // these live on from one build to the next, and a view cannot be added while its old field still holds it
        for (kept in listOf(before, hint, typed, after)) (kept.parent as? ViewGroup)?.removeView(kept)
        removeAllViews()
        setBackgroundColor(theme.bar)
        val top = LinearLayout(context)
        top.gravity = Gravity.CENTER_VERTICAL
        val leave = word("\u2039", 28f, theme.text)
        leave.includeFontPadding = false
        leave.contentDescription = Tongue.tr("Back to the emoji")
        leave.setOnClickListener { back() }
        top.addView(leave, px(46), LayoutParams.MATCH_PARENT)

        // the field reads the way its language is written
        val field = LinearLayout(context)
        field.layoutDirection = if (board.rtl) View.LAYOUT_DIRECTION_RTL else View.LAYOUT_DIRECTION_LTR
        field.gravity = Gravity.CENTER_VERTICAL
        field.background = round(theme.key, 18)
        field.setPadding(px(10), 0, px(4), 0)
        field.addView(Glyph(context, icons, "search", theme.faint, 16f), px(22), px(22))
        before.setBackgroundColor(theme.accent)
        after.setBackgroundColor(theme.accent)
        field.addView(before, LayoutParams(px(2), px(18)).apply { marginStart = px(6) })
        hint.text = "Search emoji"
        hint.textSize = 15f
        hint.setTextColor(theme.faint)
        hint.setPadding(px(3), 0, px(3), 0)
        field.addView(hint, LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT)
        typed.textSize = 16f
        typed.setTextColor(theme.text)
        typed.maxLines = 1
        typed.ellipsize = TextUtils.TruncateAt.START
        
        typed.setPadding(px(6), 0, px(1), 0)
        field.addView(typed, LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT)
        field.addView(after, LayoutParams(px(2), px(18)))
        field.addView(View(context), LayoutParams(0, 1, 1f))
        val cross = Glyph(context, icons, "close", theme.faint, 16f)
        cross.contentDescription = Tongue.tr("Clear the search")
        cross.setOnClickListener {
            query = ""
            show()
        }
        wipe = cross
        field.addView(cross, px(36), LayoutParams.MATCH_PARENT)
        top.addView(field, LayoutParams(0, px(36), 1f).apply { marginEnd = px(8) })
        addView(top, LayoutParams.MATCH_PARENT, px(44))
        addView(scroll, LayoutParams.MATCH_PARENT, px(46))
    }

    /** A key was typed. Korean letters join into syllables here too, and Vietnamese marks are placed. */
    fun type(letter: String) {
        if (query.length >= 40) return
        var next: String? = null
        if (letter.length == 1 && query.isNotEmpty()) {
            if (board.code == "ko") {
                Composer.hangul(query.last(), letter[0])?.let { next = query.dropLast(1) + it }
            } else if (board.code == "vi") {
                val word = Suggest.word(query)
                Composer.telex(word, letter[0])?.let { next = query.dropLast(word.length) + it }
            }
        }
        query = (next ?: (query + letter)).trimStart()
        show()
    }

    /** A whole word, drawn over the keys. */
    fun write(word: String) {
        query = (if (query.isEmpty() || query.endsWith(' ')) query + word else "$query $word").take(40)
        show()
    }

    /** Takes the last letter back; false when there was none. */
    fun erase(): Boolean {
        if (query.isEmpty()) return false
        val less = if (board.code == "ko") Composer.hangulBack(query.last()) else null
        query = if (less != null) query.dropLast(1) + less
        else query.dropLast(Character.charCount(query.codePointBefore(query.length)))
        show()
        return true
    }

    private fun show() {
        removeCallbacks(again)
        val none = query.isEmpty()
        hint.visibility = if (none) View.VISIBLE else View.GONE
        before.visibility = if (none) View.VISIBLE else View.GONE
        typed.visibility = if (none) View.GONE else View.VISIBLE
        after.visibility = if (none) View.GONE else View.VISIBLE
        typed.text = query
        wipe?.visibility = if (none) View.INVISIBLE else View.VISIBLE

        // the keyboard's language, and English beside it when its words are here
        val codes = listOf(board.code, "en").distinct().filter { Emojis.source(context, it) != null }
        val words = codes.map { it to Emojis.words(context, it, ready) }
        val faces = if (none) Emojis.drawn(Emojis.recent(context).ifEmpty { Emojis.toned(context, OFTEN) })
        else Emojis.drawn(Emojis.toned(context,
            words.flatMap { (code, all) -> Emojis.search(all, Suggest.low(code, query)) }.distinct().take(60)))

        row.removeAllViews()
        val wanted = codes.firstOrNull()?.takeIf { !Emojis.has(context, it) }
        if (wanted != null) offer(wanted)
        faces.forEachIndexed { i, face -> row.addView(cell(i, face), px(48), LayoutParams.MATCH_PARENT) }
        // nothing to say while the words are still being read
        if (!none && faces.isEmpty() && wanted == null && words.any { it.second.isNotEmpty() }) {
            val nothing = word(Tongue.format("No emoji for \u201c%s\u201d", query), 14f, theme.faint)
            nothing.setPadding(px(16), 0, px(16), 0)
            row.addView(nothing, LayoutParams.WRAP_CONTENT, LayoutParams.MATCH_PARENT)
        }
        scroll.scrollTo(0, 0)
        if (none || faces.isEmpty()) return
        val first = cells[0]
        first.postDelayed({
            val at = IntArray(2)
            first.getLocationOnScreen(at)
            // counts only, never what was searched for
            Log.i("Dictagram", "emoji search: ${faces.size} found, first at ${at[0] + first.width / 2} " +
                "${at[1] + first.height / 2}")
        }, 300)
    }

    /** The words of [code] are not on the phone: the way to get them stands before the results. */
    private fun offer(code: String) {
        val source = Emojis.source(context, code) ?: return
        val percent = Emojis.progress[code]
        val chip = word(when {
            percent == null -> Tongue.format("Get %s search words \u00b7 %d KB", Layouts.board(code).name,
                source.size / 1000)
            percent >= 0 -> Tongue.format("Downloading %d%%", percent)
            else -> Stopped.brief("emoji:$code")
        }, 14f, theme.accent)
        chip.background = round(theme.key, 16)
        chip.setPadding(px(14), 0, px(14), 0)
        chip.setOnClickListener {
            Emojis.fetch(context, code)
            show()
        }
        row.addView(chip, LayoutParams(LayoutParams.WRAP_CONTENT, px(34)).apply {
            gravity = Gravity.CENTER_VERTICAL
            setMargins(px(8), 0, px(4), 0)
        })
        if (percent != null && percent >= 0) postDelayed(again, 250)
    }

    private fun cell(i: Int, face: String): TextView {
        while (cells.size <= i) {
            val view = TextView(context)
            view.textSize = 28f
            view.gravity = Gravity.CENTER
            view.setOnClickListener {
                val picked = view.text.toString()
                insert(picked)
                if (remember()) Emojis.keep(context, picked)
            }
            cells.add(view)
        }
        val view = cells[i]
        view.text = face
        view.setTextColor(theme.text)
        return view
    }

    override fun onDetachedFromWindow() {
        removeCallbacks(again)
        super.onDetachedFromWindow()
    }

    private companion object {
        /** shown before anything was picked */
        val OFTEN = "\uD83D\uDE02 \u2764\uFE0F \uD83D\uDE0D \uD83E\uDD23 \uD83D\uDE0A \uD83D\uDE4F \uD83D\uDE2D \uD83D\uDE18 \uD83D\uDC4D \uD83E\uDD70 \uD83D\uDE05 \uD83D\uDD25".split(' ')
    }
}
