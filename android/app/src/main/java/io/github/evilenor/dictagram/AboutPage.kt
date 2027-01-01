package io.github.evilenor.dictagram

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Build
import android.os.SystemClock
import android.provider.Settings
import android.view.Gravity
import android.view.View
import android.view.animation.OvershootInterpolator
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout

// The About page: the mark and where to find its maker, updates, where Dictagram runs, and what else there is
// to read, each folded away until it is asked for.

private val NEWS = listOf(
    "Translate the screen: read any app in your language",
    "Translate has a section of its own",
    "See where Dictagram runs; the rest of About opens as you tap",
    "A darker, cleaner design with controls that move",
    "Swipe typing wherever a word list is published",
    "One-handed typing",
    "Skin tones: press and hold an emoji",
    "Emoji search in your language, and emoji for your words",
    "Clipboard history with pins and pictures",
    "Word suggestions, learned words and typo fixing",
    "Settings laid out like the Windows app",
    "Sound and video files to text and subtitles",
    "A file's transcript is still there after the app is closed",
    "History with your recordings: play, write again, save",
    "%d keyboard languages, each found by name",
    "On-device translation of speech and typed text",
    "The app speaks Persian, chosen at setup or on About",
)

private val LINKS = listOf(
    Triple("Website", "globe", "https://the-evilenor.vercel.app"),
    Triple("GitHub", "code", "https://github.com/Evilenor"),
    Triple("X", "at", "https://x.com/evilenor0"),
    Triple("Telegram", "send", "https://t.me/TheEvilenor"),
)

/** Where a platform stands: ready, the one in hand, being built, planned, or only thought about. */
private enum class Stage { READY, HERE, BUILDING, PLANNED, MAYBE }

private val PLATFORMS = listOf(
    Triple("Windows", "Ready: dictation, translation and files", Stage.READY),
    Triple("Android", "The one you are using", Stage.HERE),
    Triple("Linux", "Being built", Stage.BUILDING),
    Triple("macOS", "Planned, after Linux", Stage.PLANNED),
    Triple("iPhone and iPad", "Maybe, later", Stage.MAYBE),
)

private val BUILT_ON = listOf(
    Triple("TinyASR models", "Speech recognition by Telegram", "https://huggingface.co/TelegramMessenger/TinyASR"),
    Triple("tinyasr engine", "Rust, by dkaraush, Apache-2.0", "https://github.com/dkaraush/tinyasr"),
    Triple("tinytranslate", "Translation, by dkaraush, Apache-2.0", "https://github.com/dkaraush/tinytranslate"),
    Triple("Telegram for Android", "Icons and type, GPL-2.0+", "https://github.com/DrKLO/Telegram"),
    Triple("Silero VAD", "Speech detection, MIT", "https://github.com/snakers4/silero-vad"),
    Triple("FrequencyWords", "Word lists, CC BY-SA 4.0", "https://github.com/hermitdave/FrequencyWords"),
)

// One text, split when shown: written as a list of separate strings it crashed this page on Android 6, where the
// instruction the build picks for such an array (filled-new-array/range) handed back nothing.
private const val PRIVACY =
    "Speech is recognized and translated on this phone. Your words and your voice are never sent anywhere.\n" +
    "History keeps the sound of your last few dictations on this phone. Choose No audio there to keep none.\n" +
    "The text of the last file you transcribed stays on this phone until you clear it or open another.\n" +
    "No accounts, no ads, no analytics.\n" +
    "The internet is used only to download models, word lists and updates.\n" +
    "In password fields there is no dictation, translation, history, suggestion or key pop-up.\n" +
    "Screen translation, if you turn it on, reads the screen only when you ask and keeps none of it.\n" +
    "Copies are not kept when an app marks them as secret, or when made in a private field.\n" +
    "The app's data is left out of backups and phone-to-phone copies."

/** The top of the page: the mark in its own light, the name, what it is, and where to find its maker. */
private fun SettingsActivity.brand(page: LinearLayout) {
    val glow = FrameLayout(this).apply {
        background = GradientDrawable().apply {
            gradientType = GradientDrawable.RADIAL_GRADIENT
            gradientRadius = ui.dp(76).toFloat()
            colors = intArrayOf(0x8A4F6BFF.toInt(), 0x2E8B5CF6, 0x00000000)
        }
    }
    val logo = ImageView(this).apply {
        setImageResource(R.drawable.icon)
        contentDescription = "Dictagram"
        setOnClickListener {
            if (!Motion.on(context)) return@setOnClickListener
            it.scaleX = 0.8f
            it.scaleY = 0.8f
            it.animate().scaleX(1f).scaleY(1f).setDuration(420).setInterpolator(OvershootInterpolator(4f)).start()
        }
    }
    glow.addView(logo, FrameLayout.LayoutParams(ui.dp(76), ui.dp(76), Gravity.CENTER))
    page.addView(glow, LinearLayout.LayoutParams(-1, ui.dp(148)))
    ui.add(page, ui.label("Dictagram", 26f, Palette.TEXT, true).apply { gravity = Gravity.CENTER }, -20)
    ui.add(page, ui.label(Tongue.format("Version %s", Updater.version(this)), 12.5f, Palette.GREY).apply { gravity = Gravity.CENTER }, 2)
    ui.add(page, ui.label(Tongue.tr("Speak and it types. Your voice never leaves this phone."), 14f, 0xFFC9CBD4.toInt()).apply {
        gravity = Gravity.CENTER
        setPadding(ui.dp(24), 0, ui.dp(24), 0)
    }, 10)

    val links = ui.line().apply { gravity = Gravity.CENTER }
    for ((name, icon, url) in LINKS) {
        val cell = ui.column().apply {
            gravity = Gravity.CENTER_HORIZONTAL
            contentDescription = Tongue.tr(name)
            isClickable = true
            isFocusable = true
            setPadding(0, ui.dp(6), 0, ui.dp(6))
            background = ui.ripple(ui.shape(0, 16), 16)
            setOnClickListener { open(url) }
        }
        cell.addView(ui.tile(icon, 44), LinearLayout.LayoutParams(ui.dp(44), ui.dp(44)))
        cell.addView(ui.label(Tongue.tr(name), 11.5f, Palette.GREY),
            LinearLayout.LayoutParams(-2, -2).apply { topMargin = ui.dp(6) })
        links.addView(cell, LinearLayout.LayoutParams(ui.dp(76), -2))
    }
    ui.add(page, links, 14)

    val give = ui.line().apply {
        gravity = Gravity.CENTER
        minimumHeight = ui.dp(42)
        setPadding(ui.dp(20), 0, ui.dp(22), 0)
        background = ui.ripple(ui.blue(23), 23)
        isClickable = true
        isFocusable = true
        setOnClickListener { open("https://the-evilenor.vercel.app/support") }
    }
    Motion.press(give)
    give.addView(IconView(this, "heart", -1, 16, true), LinearLayout.LayoutParams(ui.dp(16), ui.dp(16)))
    give.addView(ui.label(Tongue.tr("Support Dictagram"), 13.5f, -1, true),
        LinearLayout.LayoutParams(-2, -2).apply { marginStart = ui.dp(8) })
    page.addView(give, LinearLayout.LayoutParams(-2, -2).apply {
        gravity = Gravity.CENTER_HORIZONTAL
        topMargin = ui.dp(10)
    })
    ui.add(page, ui.label(Tongue.tr("Free and open source. Donations help it grow."), 12f, Palette.GREY)
        .apply { gravity = Gravity.CENTER }, 8)
}

/** A platform's place on the way: its dot, and the line that leads on to the next. */
@SuppressLint("ViewConstructor")
private class Waypoint(context: Context, private val stage: Stage, private val first: Boolean,
    private val last: Boolean) : View(context) {
    private val dp = resources.displayMetrics.density
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val born = SystemClock.uptimeMillis()
    private val motion = Motion.on(context)

    override fun onDraw(canvas: Canvas) {
        val x = width / 2f
        val y = height / 2f
        val r = 6 * dp
        paint.pathEffect = null
        paint.style = Paint.Style.FILL
        // the way is lit as far as it has been travelled
        paint.color = if (stage == Stage.READY || stage == Stage.HERE) Palette.BLUE_TOP else Palette.EDGE
        if (!first) canvas.drawRect(x - dp, 0f, x + dp, y - r - 4 * dp, paint)
        paint.color = if (stage == Stage.READY) Palette.BLUE_TOP else Palette.EDGE
        if (!last) canvas.drawRect(x - dp, y + r + 4 * dp, x + dp, height.toFloat(), paint)
        paint.color = Palette.BLUE_TOP
        if (stage == Stage.HERE) {
            // a ring spreads from where you are, a few times, then rests
            val age = if (motion) SystemClock.uptimeMillis() - born else PULSE
            if (age < PULSE) {
                val t = (age % 1200) / 1200f
                paint.alpha = ((1 - t) * 110).toInt()
                canvas.drawCircle(x, y, r + 8 * dp * t, paint)
                paint.alpha = 255
                postInvalidateOnAnimation()
            }
        }
        if (stage == Stage.READY || stage == Stage.HERE) {
            canvas.drawCircle(x, y, r, paint)
            if (stage == Stage.HERE) {
                paint.color = -1
                canvas.drawCircle(x, y, r * 0.4f, paint)
            }
            return
        }
        paint.style = Paint.Style.STROKE
        paint.strokeWidth = 1.8f * dp
        paint.color = if (stage == Stage.BUILDING) Palette.LINK else Palette.GREY
        if (stage == Stage.MAYBE) paint.pathEffect = DashPathEffect(floatArrayOf(3 * dp, 3 * dp), 0f)
        canvas.drawCircle(x, y, r, paint)
    }

    private companion object {
        const val PULSE = 3600L
    }
}

private fun SettingsActivity.platforms(page: LinearLayout) {
    ui.title(page, "Where Dictagram runs")
    val list = ui.column().apply {
        background = ui.shape(Palette.CARD, 26, Palette.EDGE)
        setPadding(ui.dp(12), ui.dp(6), ui.dp(16), ui.dp(6))
    }
    PLATFORMS.forEachIndexed { i, (name, status, stage) ->
        val row = ui.line().apply { minimumHeight = ui.dp(54) }
        row.addView(Waypoint(this, stage, i == 0, i == PLATFORMS.lastIndex),
            LinearLayout.LayoutParams(ui.dp(28), -1).apply { marginEnd = ui.dp(12) })
        val words = ui.column()
        val reached = stage == Stage.READY || stage == Stage.HERE
        words.addView(ui.label(Tongue.tr(name), 15f, if (reached) Palette.TEXT else 0xFFC9CBD4.toInt(), reached))
        words.addView(ui.label(Tongue.tr(status), 12.5f, if (stage == Stage.HERE) Palette.LINK else Palette.GREY))
        row.addView(words, LinearLayout.LayoutParams(0, -2, 1f))
        if (stage == Stage.READY) row.addView(IconView(this, "done", Palette.GREEN, 15),
            LinearLayout.LayoutParams(ui.dp(18), ui.dp(18)))
        list.addView(row, LinearLayout.LayoutParams(-1, -2))
    }
    ui.add(page, list, 10)
}

/** One line of a list, with what marks it at its start. */
private fun SettingsActivity.marked(into: LinearLayout, mark: View, wide: Int, tall: Int, down: Int, text: String) {
    val row = ui.line().apply { gravity = Gravity.TOP }
    row.addView(mark, LinearLayout.LayoutParams(ui.dp(wide), ui.dp(tall)).apply {
        topMargin = ui.dp(down)
        marginEnd = ui.dp(10)
    })
    row.addView(ui.label(text, 13f, Palette.GREY), LinearLayout.LayoutParams(0, -2, 1f))
    ui.add(into, row, 9)
}

/** One credit: who, what they gave, and a tap to their page. */
private fun SettingsActivity.credit(into: LinearLayout, name: String, gives: String, url: String) {
    val row = ui.line().apply {
        minimumHeight = ui.dp(48)
        setPadding(ui.dp(4), ui.dp(6), 0, ui.dp(6))
        background = ui.ripple(ui.shape(0, 12), 12)
        isClickable = true
        isFocusable = true
        setOnClickListener { open(url) }
    }
    val words = ui.column()
    words.addView(ui.label(Tongue.tr(name), 14f, Palette.TEXT, true))
    words.addView(ui.label(Tongue.tr(gives), 12f, Palette.GREY))
    row.addView(words, LinearLayout.LayoutParams(0, -2, 1f))
    row.addView(IconView(this, "right", Palette.GREY, 13), LinearLayout.LayoutParams(ui.dp(18), ui.dp(18)))
    ui.add(into, row, 2)
}

internal fun SettingsActivity.aboutPage(page: LinearLayout) {
    brand(page)

    ui.gap(page)
    val tongue = ui.card(page, "globe", "App language", "The words of these pages. Typing and speech are chosen separately")
    languageChoice(tongue.body)
    val updates = ui.card(page, "download", "Updates", "New versions come from GitHub")
    val check = ui.chip("Check now") {
        val app = applicationContext
        val update = Updater.found
        Updater.status = Tongue.tr(if (update == null) "Checking" else "Starting the download")
        Thread { if (update == null) Updater.check(app) else Updater.install(app, update) }.start()
    }
    ui.add(updates.body, ui.line().apply { addView(check) }, 8)
    live.add {
        // only when it changed: setting the same text again would redraw the page twice a second
        val hint = Updater.status.ifEmpty { Tongue.tr("New versions come from GitHub") }
        if (updates.hint.text.toString() != hint) updates.hint.text = hint
        val action = Updater.found?.let { Tongue.format("Install %s", it.version) } ?: Tongue.tr("Check now")
        if (check.text.toString() != action) check.text = action
    }
    ui.option(page, "clock", "Update automatically", "Looks once a day", "autoUpdate", true) { Updater.schedule(this) }
    if (Build.VERSION.SDK_INT >= 26 && !Updater.allowed(this)) {
        val allow = ui.card(page, "download", "Allow updates to install", "Android asks this once")
        ui.actions(allow.body, listOf("Allow" to {
            startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:$packageName")))
        }))
    }

    val reset = ui.card(page, "again", "Reset all settings", "Languages, history, pins and privacy choices stay")
    ui.actions(reset.body, listOf("Reset" to {
        confirm("Put every setting back as it came?", "Reset") {
            prefs().edit().apply { RESETTABLE.forEach { remove(it) } }.apply()
            toast("Settings are back as they came")
            recreate()
        }
    }))

    platforms(page)

    ui.title(page, "More")
    val privacy = ui.fold(page, "shield", "Private by design", "Your words and voice stay on this phone")
    for (line in PRIVACY.split('\n'))
        marked(privacy, IconView(this, "done", Palette.GREEN, 13), 14, 17, 0, Tongue.tr(line))
    ui.actions(privacy, listOf("Clear recent emoji" to {
        prefs().edit().remove("emoji_recent").apply()
        toast("Recent emoji cleared")
    }))

    val news = ui.fold(page, "star", "What's new", Tongue.format("In version %s", Updater.version(this)))
    for (line in NEWS) marked(news, View(this).apply { background = ui.shape(Palette.LINK, 3) }, 5, 5, 7,
        Tongue.format(line, Layouts.boards.size))

    val built = ui.fold(page, "info", "Built on", "The open projects it stands on")
    // named as on the desktop, each with what it gives
    for ((name, gives, url) in BUILT_ON) credit(built, name, gives, url)

    val legal = ui.fold(page, "file", "License and source", "Free software, GPL-3.0 or later")
    ui.actions(legal, listOf(
        "GPL-3.0" to { notice("GNU GPL, version 3", "license.txt") },
        "Added terms" to { notice("Added terms", "added-terms.txt") },
        "Apache-2.0" to { notice("Apache License 2.0", "apache-2.0.txt") },
        "Third party" to { notice("Third party", "third-party.txt") },
        "Source code" to { open("https://github.com/Evilenor/Dictagram") },
    ))

    // the legal notice stays in plain sight: the added terms ask every copy to keep this credit line here
    ui.note(page, "Based on Dictagram by Evilenor, https://github.com/Evilenor/Dictagram")
    ui.note(page, "An independent project, not made by or affiliated with Telegram.")
}

/** A license text that ships inside the APK, readable with no internet. */
private fun SettingsActivity.notice(title: String, file: String) {
    val text = assets.open("legal/$file").bufferedReader().use { it.readText() }
    android.app.AlertDialog.Builder(this, android.R.style.Theme_Material_Dialog_Alert)
        .setTitle(Tongue.tr(title)).setMessage(text).setPositiveButton(Tongue.tr("Close"), null).create().showDressed(ui)
}
