package io.github.evilenor.dictagram

import android.app.AlertDialog
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.LinearLayout
import java.util.Locale

/** How many lines are laid out at a time: a film has well over a thousand. */
private const val STEP = 60

/** How far the list was opened, and for which file: a redraw after a fix keeps the place. */
private var wanted = STEP
private var wantedFor = ""

/** The subtitle lines of the finished file: a tap opens one to be fixed, and saved files take the change. */
internal fun SettingsActivity.subtitleLines(page: LinearLayout) {
    val lines = Transcriber.lines(this)
    if (lines.isEmpty()) return
    if (wantedFor != Transcriber.name) {
        wantedFor = Transcriber.name
        wanted = STEP
    }
    val card = ui.card(page, "text", "Subtitle lines",
        if (Transcriber.corrected(this)) "Saved and shared files use your fixes" else "Tap a line to fix it")
    val list = ui.column()
    ui.add(card.body, list, 6)
    // the times are one column, wide enough for the last of them
    val column = ui.dp(if (lines.last().first >= 3600) 66 else 48)
    lateinit var more: View
    fun fill() {
        for (at in list.childCount until minOf(lines.size, wanted)) {
            list.addView(lineRow(at, lines[at].first, lines[at].second, column), -1, -2)
        }
        more.visibility = if (list.childCount < lines.size) View.VISIBLE else View.GONE
    }
    more = ui.chip("Show more lines") {
        wanted += STEP
        fill()
    }
    ui.add(card.body, more, 8)
    fill()
}

private fun moment(seconds: Float): String {
    val s = seconds.toInt()
    return if (s < 3600) "%d:%02d".format(Locale.US, s / 60, s % 60)
    else "%d:%02d:%02d".format(Locale.US, s / 3600, s / 60 % 60, s % 60)
}

private fun SettingsActivity.lineRow(at: Int, start: Float, words: String, column: Int) = ui.line().apply {
    gravity = Gravity.TOP
    minimumHeight = ui.dp(48)
    setPadding(ui.dp(4), ui.dp(12), ui.dp(4), ui.dp(12))
    background = ui.ripple(ui.shape(0, 12), 12)
    isClickable = true
    isFocusable = true
    addView(ui.label(moment(start), 12f, Palette.GREY).apply { fontFeatureSettings = "tnum" }, column, -2)
    addView(ui.label(words, 14.5f).apply {
        textDirection = View.TEXT_DIRECTION_FIRST_STRONG
        // a right-to-left line starts at the right, as the transcript above it does
        textAlignment = View.TEXT_ALIGNMENT_TEXT_START
    }, LinearLayout.LayoutParams(0, -2, 1f))
    setOnClickListener { fixLine(at, start, words) }
}

private fun SettingsActivity.fixLine(at: Int, start: Float, words: String) {
    val field = ui.field("Empty removes the line").apply {
        textDirection = View.TEXT_DIRECTION_FIRST_STRONG
        setText(words)
        setSelection(text.length)
    }
    val box = FrameLayout(this).apply {
        setPadding(ui.dp(20), ui.dp(14), ui.dp(20), 0)
        addView(field)
    }
    val dialog = AlertDialog.Builder(this).setTitle(Tongue.format("Line at %s", moment(start))).setView(box)
        .setPositiveButton(Tongue.tr("Keep")) { _, _ ->
            Transcriber.correct(this, at, field.text.toString())
            redraw()
        }
        .setNegativeButton(Tongue.tr("Cancel"), null)
        .create()
    // the keyboard comes up with the window: fixing words is all it is for
    dialog.window?.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE)
    field.requestFocus()
    dialog.showDressed(ui)
}