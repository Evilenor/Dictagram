package io.github.evilenor.dictagram

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Shader
import android.text.TextUtils
import android.text.format.DateFormat
import android.text.format.DateUtils
import android.transition.ChangeBounds
import android.transition.Fade
import android.transition.TransitionManager
import android.transition.TransitionSet
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.animation.DecelerateInterpolator
import android.widget.LinearLayout
import android.widget.TextView
import java.io.File
import java.util.Date
import kotlin.math.abs

// The History page, after the desktop window: what is kept, then the dictations under their days,
// one surface a day, each row opening into its words, its recording and what can be done with them.

private fun clock(millis: Int) = "%d:%02d".format(millis / 60_000, millis / 1000 % 60)

internal fun SettingsActivity.historyPage(page: LinearLayout) {
    History.tidy(this)
    historyBar(page)
    if (History.all(this).isEmpty()) {
        ui.note(page, if (History.on(this)) "Nothing dictated yet" else "New dictations are not saved")
        return
    }
    val list = ui.column()
    var query = ""
    var limit = 40
    /** folds the card that is open */
    var shut: (() -> Unit)? = null
    fun fill() {
        list.removeAllViews()
        shut = null
        val found = History.all(this).filter { it.text.contains(query.trim(), ignoreCase = true) }
        var day = ""
        for (entry in found.take(limit)) {
            val of = if (DateUtils.isToday(entry.time)) "Today"
            else if (DateUtils.isToday(entry.time + DateUtils.DAY_IN_MILLIS)) "Yesterday"
            else DateFormat.getMediumDateFormat(this).format(Date(entry.time))
            if (of != day) {
                day = of
                ui.add(list, ui.line().apply { addView(ui.label(Tongue.tr(day), 12.5f, Palette.LINK, true).apply { background = ui.shape(Palette.CARD, 16, Palette.EDGE); setPadding(ui.dp(14), ui.dp(6), ui.dp(14), ui.dp(6)) }) }, 18)
            }
            val card = EntryCard(this, entry) { fill() }
            card.setOnClickListener {
                val opening = historyOpen != entry.key
                if (Motion.on(this)) TransitionManager.beginDelayedTransition(page, TransitionSet()
                    .addTransition(ChangeBounds()).addTransition(Fade())
                    .setDuration(240).setInterpolator(DecelerateInterpolator(1.6f)))
                shut?.invoke()
                Player.pause()
                historyOpen = if (opening) entry.key else ""
                card.open(opening)
                shut = if (opening) ({ card.open(false) }) else null
            }
            if (historyOpen == entry.key) {
                card.open(true)
                shut = { card.open(false) }
            }
            ui.add(list, Group(this).apply { addView(card, LinearLayout.LayoutParams(-1, -2)) }, 8)
        }
        if (found.isEmpty()) ui.note(list, "Nothing matches")
        if (found.size > limit) ui.actions(list, listOf("Show more" to {
            limit += 40
            fill()
        }))
    }
    ui.search(page, "Type to search your dictations") {
        query = it
        fill()
    }
    ui.add(page, list)
    fill()
    var ended = Rewriter.done
    live.add {
        if (Rewriter.done != ended) {
            ended = Rewriter.done
            if (Rewriter.error.isNotEmpty()) toast(Rewriter.error)
            fill()
        }
    }
}

/** The switch, how many recordings are kept, and what concerns all of them. */
private fun SettingsActivity.historyBar(page: LinearLayout) {
    val count = History.all(this).size
    val on = History.on(this)
    val keep = History.keepAudio(this)
    val hint = when {
        !on -> "Not saving"
        keep == 0 -> Tongue.format("%d saved, no audio", count)
        else -> Tongue.format("%d saved, audio of the last %d", count, keep)
    }
    val toggle = Toggle(this, on).apply { contentDescription = Tongue.tr("Keep history") }
    val card = ui.card(page, "clock", "Keep history", hint, toggle)
    // the head of the card is the switch; what is under it has its own buttons
    (card.title.parent.parent as View).setOnClickListener {
        toggle.on = !toggle.on
        prefs().edit().putBoolean("history", toggle.on).apply()
        toggle.postDelayed({ redraw() }, 180)
    }
    // one row, as on Windows: how many recordings, then what concerns all of them
    val row = ui.line()
    val track = ui.column()
    if (on) {
        val choices = listOf(0, 5, 10, 25)
        ui.tabs(track, listOf("No audio", "5", "10", "25"), choices.indexOf(keep), 0) {
            Player.stop()
            History.keepOnly(this, choices[it])
            redraw()
        }
    }
    row.addView(track, LinearLayout.LayoutParams(0, -2, 1f))
    if (count > 0) {
        fun beside() = LinearLayout.LayoutParams(-2, -2).apply { marginStart = ui.dp(8) }
        row.addView(ActButton(ui, "download", "Save as text") {
            ask(Intent(Intent.ACTION_CREATE_DOCUMENT).setType("text/plain")
                .putExtra(Intent.EXTRA_TITLE, "dictagram-history.txt"), SettingsActivity.SAVE_HISTORY)
        }, beside())
        row.addView(ActButton(ui, "trash", "Clear all but starred") {
            if (it.armed) {
                Player.stop()
                History.clear(this, true)
                redraw()
            } else it.arm("Delete?")
        }, beside())
    }
    ui.add(card.body, row, 10)
    if (on && keep > 0) ui.add(card.body,
        ui.label(Tongue.tr("Audio stays on this phone. Private fields are never recorded."), 12f, Palette.GREY), 8)
}

/** One dictation: two lines of it until it is opened. */
@SuppressLint("ViewConstructor")
private class EntryCard(activity: SettingsActivity, entry: Entry, changed: () -> Unit) : LinearLayout(activity) {
    private val ui = activity.ui
    private val words: TextView
    private val arrow = IconView(activity, "down", Palette.GREY, 13)
    private val detail = ui.column()

    init {
        orientation = VERTICAL
        setPadding(ui.dp(14), ui.dp(11), ui.dp(12), ui.dp(10))
        tag = 14
        isClickable = true
        isFocusable = true
        val writing = entry.audio.isNotEmpty() && Rewriter.busy == entry.audio
        val shown = when {
            entry.text.isNotEmpty() -> entry.text
            writing -> Tongue.tr("Writing it out\u2026")
            else -> Tongue.tr("Not written yet. Open it and choose Write again.")
        }
        words = ui.label(shown, 15f, if (entry.text.isEmpty()) Palette.GREY else Palette.TEXT)
        // Persian starts from the right, English from the left
        words.textDirection = View.TEXT_DIRECTION_FIRST_STRONG
        words.textAlignment = View.TEXT_ALIGNMENT_TEXT_START
        words.setLineSpacing(0f, 1.1f)
        ui.add(this, words)

        val file = History.recording(activity, entry)
        val meta = ui.line()
        if (entry.star) meta.addView(IconView(activity, "star", STAR, 12, true),
            LayoutParams(ui.dp(12), ui.dp(12)).apply { marginEnd = ui.dp(6) })
        var about = DateFormat.getTimeFormat(activity).format(Date(entry.time))
        if (file != null) about += "   " + clock(Tape.millis(file))
        if (entry.language.isNotEmpty()) about += "   " + Models.name(entry.language)
        if (writing && entry.text.isNotEmpty()) about += "   " + Tongue.tr("writing again\u2026")
        meta.addView(ui.label(about, 12f, Palette.GREY), LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f))
        meta.addView(arrow, LayoutParams(ui.dp(18), ui.dp(18)))
        ui.add(this, meta, 5)

        if (file != null) ui.add(detail, Playbar(activity, file), 8)
        val row = ui.line()
        fun put(button: View) = row.addView(button, LayoutParams(-2, -2).apply { marginEnd = ui.dp(6) })
        if (entry.text.isNotEmpty()) put(ActButton(ui, "copy", "Copy") {
            activity.copy(entry.text)
            it.done()
        })
        if (file != null) {
            put(ActButton(ui, "again", "Write again") {
                if (Rewriter.busy.isNotEmpty()) activity.toast("Another recording is being written out")
                else {
                    Rewriter.start(activity, entry)
                    changed()
                }
            })
            put(ActButton(ui, "download", "Save audio") {
                History.saving = entry.audio
                activity.ask(Intent(Intent.ACTION_CREATE_DOCUMENT).setType("audio/wav")
                    .putExtra(Intent.EXTRA_TITLE, "dictagram-${entry.audio}"), SettingsActivity.SAVE_AUDIO)
            })
        }
        put(ActButton(ui, "star", if (entry.star) "Unstar" else "Star", if (entry.star) STAR else Palette.TEXT,
            entry.star) {
            History.star(activity, entry)
            changed()
        })
        // what throws away stands apart, at the far end
        row.addView(View(activity), LayoutParams(0, 1, 1f))
        fun remove() {
            Player.stop()
            History.delete(activity, entry)
            changed()
        }
        row.addView(ActButton(ui, "trash", "Delete", Palette.RED) {
            // a starred one was marked to be kept: ask in words; the others ask on the button itself
            if (entry.star) activity.confirm("Delete this starred dictation?", "Delete") { remove() }
            else if (it.armed) remove()
            else it.arm("Delete?")
        }, LayoutParams(-2, -2))
        ui.add(detail, row, 8)
        ui.add(this, detail)
        open(false)
    }

    fun open(yes: Boolean) {
        words.maxLines = if (yes) Int.MAX_VALUE else 2
        words.ellipsize = if (yes) null else TextUtils.TruncateAt.END
        detail.visibility = if (yes) View.VISIBLE else View.GONE
        arrow.icon = if (yes) "up" else "down"
        // the open one is lifted a shade above its neighbours
        background = ui.ripple(ui.shape(if (yes) 0xFF1B1B21.toInt() else 0, 0), 0)
    }

    private companion object {
        const val STAR = 0xFFF5A623.toInt()
    }
}

/** The play button, the line to seek on and the time, as on the History card of the desktop window. */
@SuppressLint("ViewConstructor")
private class Playbar(context: Context, private val file: File) : View(context) {
    private val dp = resources.displayMetrics.density
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val box = RectF()
    private val icons = Icons()
    private val length = maxOf(1, Tape.millis(file))
    private val blue = LinearGradient(0f, 3 * dp, 0f, 37 * dp, Palette.BLUE_TOP, Palette.BLUE_LOW, Shader.TileMode.CLAMP)
    private val slop = ViewConfiguration.get(context).scaledTouchSlop
    private var downX = 0f
    private var downY = 0f
    private var dragging = false

    init {
        isClickable = true
        isFocusable = true
        contentDescription = Tongue.tr("Play recording")
    }

    private val from get() = 46 * dp
    private val to get() = width - 76 * dp

    override fun onMeasure(widthSpec: Int, heightSpec: Int) =
        setMeasuredDimension(MeasureSpec.getSize(widthSpec), (40 * dp).toInt())

    override fun onDraw(canvas: Canvas) {
        val middle = height / 2f
        val playing = Player.playing(file)
        val at = minOf(Player.at(file), length)
        paint.shader = blue
        canvas.drawCircle(17 * dp, middle, 17 * dp, paint)
        paint.shader = null
        icons.draw(canvas, if (playing) "pause" else "play", 17 * dp, middle, 15 * dp, -1, true)

        val end = maxOf(from, to)
        val here = from + (end - from) * at / length
        paint.color = Palette.CHIP
        box.set(from, middle - 2 * dp, end, middle + 2 * dp)
        canvas.drawRoundRect(box, 2 * dp, 2 * dp, paint)
        paint.color = Palette.LINK
        box.right = maxOf(here, from + 4 * dp)
        canvas.drawRoundRect(box, 2 * dp, 2 * dp, paint)
        paint.color = -1
        canvas.drawCircle(here, middle, 6 * dp, paint)

        paint.color = Palette.GREY
        paint.textSize = 11.5f * resources.displayMetrics.scaledDensity
        paint.textAlign = Paint.Align.RIGHT
        canvas.drawText("${clock(at)} / ${clock(length)}", width.toFloat(), middle + 4 * dp, paint)

        val says = Tongue.tr(if (playing) "Pause recording" else "Play recording")
        if (contentDescription != says) contentDescription = says
        if (playing) postInvalidateDelayed(40)
    }

    private fun seek(x: Float) {
        Player.seek(file, (x - from) / maxOf(1f, to - from))
        invalidate()
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                downX = e.x
                downY = e.y
                dragging = false
            }
            MotionEvent.ACTION_MOVE -> {
                // sideways on the line seeks; up and down stays the page's scroll
                if (!dragging && downX >= 38 * dp && abs(e.x - downX) > slop && abs(e.x - downX) > abs(e.y - downY)) {
                    dragging = true
                    parent.requestDisallowInterceptTouchEvent(true)
                }
                if (dragging) seek(e.x)
            }
            MotionEvent.ACTION_UP -> {
                if (dragging) seek(e.x)
                else if (downX < 40 * dp) performClick()
                else seek(e.x)
            }
        }
        return true
    }

    override fun performClick(): Boolean {
        super.performClick()
        if (!Player.toggle(file)) (context as SettingsActivity).toast("This recording cannot be played")
        invalidate()
        return true
    }
}
