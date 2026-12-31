package io.github.evilenor.dictagram

import android.annotation.SuppressLint
import android.content.Context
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
import android.widget.GridView
import android.widget.LinearLayout
import android.widget.PopupWindow
import android.widget.TextView

/** The five skin tones, for the hands and people of the panel. */
internal object Tones {
    private val people = ("👍 👎 👌 ✌ 🤞 🤟 🤘 🤙 👈 👉 👆 👇 ☝ ✋ 🖖 👋 ✊ 👊 👏 🙌 👐 🤲 🙏 ✍ 💪 👶 👦 👧 👨 👩 👴 👵 " +
        "🙅 🙆 💁 🙋 🤦 🤷 💃 🕺 🚶 🏃 🏂 🏋 🏊 🚴").split(' ').toSet()
    private val range = 0x1F3FB..0x1F3FF

    // these three are drawn as black and white signs unless they ask to be emoji
    private val thin = setOf("\u270C", "\u261D", "\u270D")

    /** [face] without its tone: what tone 0 shows, and what a choice is filed under. */
    fun base(face: String): String {
        val bare = if (face.length > 2 && face.codePointBefore(face.length) in range) face.dropLast(2) else face
        return if (bare in thin) bare + "\uFE0F" else bare
    }

    fun takes(face: String) = base(face).removeSuffix("\uFE0F") in people

    /** [face] in tone 1 to 5; 0 is the plain one, and what takes no tone stays as it is. */
    fun of(face: String, tone: Int): String {
        val plain = base(face)
        return if (tone !in 1..5 || !takes(face)) plain
        else plain.removeSuffix("\uFE0F") + String(Character.toChars(range.first + tone - 1))
    }
}

/** The emoji panel: recent ones first, then by kind, with letters and delete underneath. */
class EmojiView(
    context: Context,
    private val send: (Act, String) -> Unit,
    private val back: () -> Unit,
    /** false in password and incognito fields: the pick is not kept in the recent ones */
    private val remember: () -> Boolean,
) : LinearLayout(context) {

    private val dp = resources.displayMetrics.density
    private val prefs = Models.prefs(context)
    private var theme = Theme(context)
    private var shown = emptyList<String>()
    private var chosen = 0
    private val tabs = LinearLayout(context)
    private val grid = GridView(context)
    private var offer: PopupWindow? = null

    private val kinds = listOf(
        "🕘" to "",
        "😀" to "😀 😃 😄 😁 😆 😅 🤣 😂 🙂 🙃 😉 😊 😇 🥰 😍 🤩 😘 😗 😚 😙 😋 😛 😜 🤪 😝 🤑 🤗 🤭 🤫 🤔 🤐 🤨 😐 😑 😶 😏 😒 🙄 😬 😌 😔 😪 🤤 😴 😷 🤒 🤕 🤢 🤮 🥵 🥶 🥴 😵 🤯 🤠 🥳 😎 🤓 🧐 😕 😟 🙁 😮 😲 😳 🥺 😦 😨 😰 😥 😢 😭 😱 😖 😣 😞 😓 😩 😫 🥱 😤 😡 😠 🤬 😈 💀 💩 🤡 👻 👽 🤖 🙈 🙉 🙊",
        "👍" to "👍 👎 👌 ✌\uFE0F 🤞 🤟 🤘 🤙 👈 👉 👆 👇 ☝\uFE0F ✋ 🖖 👋 ✊ 👊 👏 🙌 👐 🤲 🤝 🙏 ✍\uFE0F 💪 👀 👅 👄 👶 👦 👧 👨 👩 👴 👵 🙅 🙆 💁 🙋 🤦 🤷 💃 🕺 🚶 🏃 👫 👪",
        "❤" to "❤ 🧡 💛 💚 💙 💜 🖤 🤍 💔 💕 💞 💓 💗 💖 💘 💝 💯 ✅ ❌ ❓ ❗ ⚠ 🔥 ✨ ⭐ 🌟 💫 💥 💦 💤 🎵 ➕ ➖ ✔ 🔴 🟢 🔵 ⚫ ⚪ 🇮🇷",
        "🐻" to "🐶 🐱 🐭 🐰 🦊 🐻 🐼 🐨 🐯 🦁 🐮 🐷 🐸 🐵 🐔 🐧 🐦 🦆 🦅 🦉 🐺 🐴 🦄 🐝 🦋 🐌 🐞 🐢 🐍 🐙 🐠 🐬 🐳 🦈 🐘 🐪 🐈 🌵 🎄 🌳 🌴 🌱 🍀 🍁 🌷 🌹 🥀 🌺 🌸 🌻 🌞 🌙 🌍 ⚡ ❄ 🌈 ☁ 🌧 🌊",
        "🍔" to "🍏 🍎 🍊 🍋 🍌 🍉 🍇 🍓 🍒 🍑 🥭 🍍 🥝 🍅 🍆 🥑 🥒 🌶 🌽 🥕 🥔 🍞 🧀 🍳 🥓 🥩 🍗 🌭 🍔 🍟 🍕 🌮 🥗 🍝 🍜 🍲 🍛 🍣 🍚 🍦 🍰 🎂 🍭 🍫 🍿 🍩 🍪 ☕ 🍵 🥤 🍺 🍻 🥂 🍷 🍹",
        "🚗" to "🚗 🚕 🚌 🏎 🚓 🚑 🚒 🚚 🚜 🏍 🚲 🚨 ✈ 🚀 🛸 🚁 ⛵ 🚢 ⚓ ⛽ 🚦 🗽 🗼 🏰 🎡 🎢 🏖 🏝 ⛰ 🏔 🏕 🏠 🏢 🏥 🏦 🏨 🏫 🕌 ⛪ 🌃 🌄 🌅 🌆",
        "⚽" to "⚽ 🏀 🏈 ⚾ 🎾 🏐 🎱 🏓 🏸 🥊 🥋 ⛸ 🏂 🏋 🏊 🚴 🏆 🥇 🥈 🥉 🏅 🎨 🎬 🎤 🎧 🎹 🥁 🎷 🎺 🎸 🎻 🎲 🎯 🎳 🎮 🧩 🎁 🎈 🎉 🎊",
        "💡" to "⌚ 📱 💻 ⌨ 🖥 🖨 💾 💿 📷 📹 📞 📺 📻 ⏰ ⏳ 🔋 🔌 💡 🔦 💸 💵 💳 💎 🔧 🔨 🛠 ⚙ 💊 💉 🌡 🔑 🚪 🛏 ✉ 📦 📄 📊 📈 📅 📁 📚 📖 🔖 📎 📌 📍 ✂ ✏ 🔍 🔒 🔓",
    )

    init {
        orientation = VERTICAL
        grid.selector = android.graphics.drawable.ColorDrawable(0)
        grid.adapter = object : BaseAdapter() {
            override fun getCount() = shown.size
            override fun getItem(i: Int) = shown[i]
            override fun getItemId(i: Int) = i.toLong()
            override fun getView(i: Int, old: View?, parent: ViewGroup): View {
                val view = old as? TextView ?: TextView(context).apply {
                    textSize = 28f
                    gravity = Gravity.CENTER
                    setTextColor(theme.text)
                    height = (48 * dp).toInt()
                }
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
        addView(tabs, LayoutParams.MATCH_PARENT, (42 * dp).toInt())
        addView(grid, LayoutParams(LayoutParams.MATCH_PARENT, 0, 1f))
    }

    private fun label(text: String, size: Float, weight: Float, into: LinearLayout): TextView {
        val view = TextView(context).apply {
            this.text = text
            textSize = size
            gravity = Gravity.CENTER
            setTextColor(theme.text)
        }
        into.addView(view, LayoutParams(0, LayoutParams.MATCH_PARENT, weight))
        return view
    }

    /** Called each time the panel opens. */
    @SuppressLint("ClickableViewAccessibility")
    fun open(letters: String) {
        theme = Theme(context)
        setBackgroundColor(theme.back)
        tabs.setBackgroundColor(theme.bar)
        tabs.removeAllViews()
        kinds.forEachIndexed { i, (icon, _) -> label(icon, 18f, 1f, tabs).setOnClickListener { select(i) } }
        if (childCount > 2) removeViewAt(2)
        val row = LinearLayout(context)
        label(letters, 17f, 1.5f, row).setOnClickListener { back() }
        label("␣", 20f, 4f, row).setOnClickListener { send(Act.SPACE, "") }
        val delete = label("⌫", 20f, 1.5f, row)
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
        addView(row, LayoutParams.MATCH_PARENT, (48 * dp).toInt())
        grid.numColumns = maxOf(6, (resources.displayMetrics.widthPixels / (46 * dp)).toInt())
        select(if (recent().isEmpty()) 1 else 0)
    }

    private fun recent() = (prefs.getString("emoji_recent", "") ?: "").split(' ').filter { it.isNotEmpty() }

    private fun select(kind: Int) {
        closeTones()
        chosen = kind
        fill()
        for (i in 0 until tabs.childCount) {
            tabs.getChildAt(i).setBackgroundColor(if (i == chosen) theme.pressed else 0)
        }
        grid.setSelection(0)
    }

    /** The chosen kind's emoji, each in the tone last picked for it. */
    private fun fill() {
        val toned = tones().associateBy { Tones.base(it) }
        val all = if (chosen == 0) recent() else kinds[chosen].second.split(' ').map { toned[it] ?: it }
        // an old Android shows a box for emoji it does not have: leave those out
        val paint = Paint()
        shown = if (Build.VERSION.SDK_INT >= 23) all.filter { paint.hasGlyph(it) } else all
        (grid.adapter as BaseAdapter).notifyDataSetChanged()
    }

    private fun tones() = (prefs.getString("emoji_tones", "") ?: "").split(' ').filter { it.isNotEmpty() }

    private fun keepTone(face: String) {
        val rest = tones().filter { Tones.base(it) != Tones.base(face) }
        val all = if (face == Tones.base(face)) rest else rest + face
        prefs.edit().putString("emoji_tones", all.joinToString(" ")).apply()
    }

    /** A held hand or person offers its tones above it; the one picked stays that emoji's from then on. */
    private fun offerTones(over: View, face: String): Boolean {
        // Android 6 and older draw a tone as a square of its own, so nothing is offered there
        if (Build.VERSION.SDK_INT < 24 || !Tones.takes(face)) return false
        val paint = Paint()
        val faces = (0..5).map { Tones.of(face, it) }.filter { paint.hasGlyph(it) }
        if (faces.size < 2) return false
        closeTones()
        val cell = (44 * dp).toInt()
        val pad = (4 * dp).toInt()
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
                if (remember()) keepTone(one)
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
        if (!remember()) return
        val list = listOf(emoji) + recent().filter { it != emoji }
        prefs.edit().putString("emoji_recent", list.take(32).joinToString(" ")).apply()
    }
}
