package io.github.evilenor.dictagram

import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams
import android.widget.LinearLayout
import android.widget.TextView

/** Under the dictation panel: the language the speech is translated into, and the translation itself. */
class TranslateBar(context: Context, pick: () -> Unit) : LinearLayout(context) {
    private val dp = resources.displayMetrics.density
    private fun dp(n: Int) = (n * dp + 0.5f).toInt()

    private fun shape(color: Int) = GradientDrawable().apply {
        setColor(color)
        cornerRadius = 18 * dp
    }

    private val chip = TextView(context).apply {
        textSize = 14f
        gravity = Gravity.CENTER
        minHeight = dp(40)
        setPadding(dp(14), 0, dp(14), 0)
        setOnClickListener { pick() }
    }

    private val out = TextView(context).apply {
        textSize = 16f
        maxLines = 3
        textDirection = View.TEXT_DIRECTION_FIRST_STRONG
        setPadding(dp(12), 0, dp(4), 0)
    }

    init {
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = dp(64)
        setPadding(dp(12), dp(6), dp(12), dp(8))
        addView(chip, LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT)
        addView(out, LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f))
    }

    /** [language] is the English name of the target, "" when nothing is translated. */
    fun reset(language: String) {
        val theme = Theme(context)
        chip.background = shape(theme.key)
        chip.setTextColor(if (language.isEmpty()) theme.faint else theme.accent)
        chip.text = if (language.isEmpty()) "Translate" else "\u2192 $language"
        out.setTextColor(theme.text)
        out.text = ""
    }

    /** A long translation shows its end, where the speaker is. */
    fun show(text: String) {
        out.text = if (text.length <= 140) text else "\u2026" + text.takeLast(140).substringAfter(' ')
    }
}
