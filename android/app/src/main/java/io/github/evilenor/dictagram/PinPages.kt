package io.github.evilenor.dictagram

import android.text.Editable
import android.text.InputFilter
import android.text.InputType
import android.text.TextUtils
import android.text.TextWatcher
import android.view.Gravity
import android.view.View
import android.widget.EditText
import android.widget.ImageView
import android.widget.LinearLayout
import java.util.concurrent.Executors

private val pictures = Executors.newSingleThreadExecutor()

/** A field whose words are passed on as they are typed. */
private fun SettingsActivity.typed(hint: String, start: String, into: (String) -> Unit) = ui.field(hint).apply {
    setText(start)
    textDirection = View.TEXT_DIRECTION_FIRST_STRONG
    addTextChangedListener(object : TextWatcher {
        override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
        override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
        override fun afterTextChanged(s: Editable?) = into(s?.toString().orEmpty())
    })
}

/** A shortcut is one word, typed as it is: nothing corrects or capitalizes it. */
private fun EditText.asShortcut() {
    inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
    filters = arrayOf(InputFilter.LengthFilter(ClipRules.CUT))
}

/** The pinned copies: a text kept by hand, the shortcut each one answers to, and their order. */
internal fun SettingsActivity.pinsPage(page: LinearLayout) {
    val add = ui.card(page, "pin", "Keep a text", "It stays until you remove it")
    val text = typed("The text, such as your address", pinText) { pinText = it }.apply {
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE
        minLines = 2
        gravity = Gravity.TOP
    }
    val cut = typed("Shortcut, such as adr (optional)", pinCut) { pinCut = it }.apply { asShortcut() }
    ui.add(add.body, text, 10)
    ui.add(add.body, cut, 8)
    ui.actions(add.body, listOf("Pin it" to {
        when {
            pinText.isBlank() -> toast("Write the text first")
            !ClipRules.keeps(pinText) -> toast(Tongue.format("Too long to keep: %d letters at most", ClipRules.LONGEST))
            ClipRules.taken(Clips.all(this), pinText, pinCut) -> toast("Another pin already uses that shortcut")
            else -> {
                Clips.keepAs(this, pinText, pinCut)
                pinText = ""
                pinCut = ""
                redraw()
            }
        }
    }))
    ui.note(page, "Type a pin's shortcut in any app and its whole text is offered above the keys.")

    val pins = Clips.all(this).filter { it.pinned }
    ui.title(page, "Pinned")
    if (pins.isEmpty()) ui.note(page, "Nothing yet. Pin a copy in the keyboard's clipboard, or keep a text above.")
    pins.forEachIndexed { i, clip -> pinned(page, clip, i, pins.size) }
}

/** One pinned copy: what it is, its shortcut, and the buttons that move or remove it. */
private fun SettingsActivity.pinned(page: LinearLayout, clip: Clip, at: Int, count: Int) {
    val card = ui.card(page, null, "Picture")
    // the pinned words are the person's own: never looked up as one of the app's
    if (!clip.pic) card.title.text = clip.text.trim()
    card.title.maxLines = 3
    card.title.ellipsize = TextUtils.TruncateAt.END
    if (clip.pic) {
        val picture = ImageView(this).apply {
            scaleType = ImageView.ScaleType.CENTER_CROP
            background = ui.shape(Palette.CHIP, 14)
            clipToOutline = true
        }
        card.body.addView(picture, LinearLayout.LayoutParams(ui.dp(120), ui.dp(90)).apply { topMargin = ui.dp(8) })
        val file = Pics.file(this, clip.text)
        val side = ui.dp(120)
        if (file != null) pictures.execute {
            val small = Pics.thumb(file, side) ?: return@execute
            picture.post { picture.setImageBitmap(small) }
        }
    } else {
        val warning = ui.label(Tongue.tr("Another pin uses this shortcut, so it is not saved."), 12.5f, Palette.RED)
        warning.visibility = View.GONE
        val field = typed("Shortcut (optional)", clip.cut) {
            warning.visibility = if (ClipRules.taken(Clips.all(this), clip.text, it)) View.VISIBLE else View.GONE
            Clips.keepAs(this, clip.text, it)
        }.apply { asShortcut() }
        ui.add(card.body, field, 10)
        ui.add(card.body, warning, 4)
    }
    val actions = ArrayList<Pair<String, () -> Unit>>()
    fun move(by: Int) {
        Clips.move(this, clip, by)
        redraw()
    }
    if (at > 0) actions.add("Move up" to { move(-1) })
    if (at < count - 1) actions.add("Move down" to { move(1) })
    actions.add("Remove" to {
        confirm(if (clip.pic) "Remove this pinned picture?" else "Remove this pinned text?", "Remove") {
            Clips.delete(this, clip)
            Clips.tidy(this)
            redraw()
        }
    })
    ui.actions(card.body, actions)
}
