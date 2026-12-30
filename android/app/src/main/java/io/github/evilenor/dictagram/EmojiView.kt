package io.github.evilenor.dictagram

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Paint
import android.os.Build
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams
import android.widget.BaseAdapter
import android.widget.GridView
import android.widget.LinearLayout
import android.widget.TextView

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

    private val kinds = listOf(
        "🕘" to "",
        "😀" to "😀 😃 😄 😁 😆 😅 🤣 😂 🙂 🙃 😉 😊 😇 🥰 😍 🤩 😘 😗 😚 😙 😋 😛 😜 🤪 😝 🤑 🤗 🤭 🤫 🤔 🤐 🤨 😐 😑 😶 😏 😒 🙄 😬 😌 😔 😪 🤤 😴 😷 🤒 🤕 🤢 🤮 🥵 🥶 🥴 😵 🤯 🤠 🥳 😎 🤓 🧐 😕 😟 🙁 😮 😲 😳 🥺 😦 😨 😰 😥 😢 😭 😱 😖 😣 😞 😓 😩 😫 🥱 😤 😡 😠 🤬 😈 💀 💩 🤡 👻 👽 🤖 🙈 🙉 🙊",
        "👍" to "👍 👎 👌 ✌ 🤞 🤟 🤘 🤙 👈 👉 👆 👇 ☝ ✋ 🖖 👋 ✊ 👊 👏 🙌 👐 🤲 🤝 🙏 ✍ 💪 👀 👅 👄 👶 👦 👧 👨 👩 👴 👵 🙅 🙆 💁 🙋 🤦 🤷 💃 🕺 🚶 🏃 👫 👪",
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
        chosen = kind
        val all = if (kind == 0) recent() else kinds[kind].second.split(' ')
        // an old Android shows a box for emoji it does not have: leave those out
        val paint = Paint()
        shown = if (Build.VERSION.SDK_INT >= 23) all.filter { paint.hasGlyph(it) } else all
        for (i in 0 until tabs.childCount) {
            tabs.getChildAt(i).setBackgroundColor(if (i == chosen) theme.pressed else 0)
        }
        (grid.adapter as BaseAdapter).notifyDataSetChanged()
        grid.setSelection(0)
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
