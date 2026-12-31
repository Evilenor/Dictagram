package io.github.evilenor.dictagram

import android.Manifest
import android.app.Activity
import android.app.AlertDialog
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams
import android.view.WindowManager
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Switch
import android.widget.TextView
import android.widget.Toast

/** Settings in the colors of the dictation panel. Plain views and no libraries, so the APK stays small. */
class SettingsActivity : Activity() {
    private companion object {
        const val BACK = 0xFF0C0C0F.toInt()
        const val CARD = 0xFF17181E.toInt()
        const val RAISED = 0xFF262833.toInt()
        const val TEXT = 0xFFF5F6F8.toInt()
        const val FAINT = 0xFF8E919B.toInt()
        const val ACCENT = 0xFF3D8BFD.toInt()
    }

    private class Step(val badge: TextView, val number: Int, val done: () -> Boolean) {
        var shown: Boolean? = null
    }

    private val ui = Handler(Looper.getMainLooper())
    private val steps = mutableListOf<Step>()
    private val packRows = mutableListOf<Pair<Pack, TextView>>()
    private val themes = mutableListOf<Pair<String, TextView>>()
    private lateinit var page: LinearLayout
    private lateinit var status: TextView
    private lateinit var speech: TextView
    private lateinit var news: TextView
    private lateinit var updateButton: TextView
    private lateinit var translateTo: TextView
    private lateinit var translatePacks: View
    private lateinit var translateNote: TextView
    private lateinit var translateGet: TextView
    private val tick = object : Runnable {
        override fun run() {
            refresh()
            ui.postDelayed(this, 500)
        }
    }

    private fun dp(n: Int) = (n * resources.displayMetrics.density + 0.5f).toInt()

    private fun shape(color: Int, radius: Int) = GradientDrawable().apply {
        setColor(color)
        cornerRadius = dp(radius).toFloat()
    }

    private fun touchable(color: Int, radius: Int) =
        RippleDrawable(ColorStateList.valueOf(0x33FFFFFF), shape(color, radius), shape(-1, radius))

    private fun label(value: String, size: Float, color: Int = TEXT, bold: Boolean = false) = TextView(this).apply {
        text = value
        textSize = size
        setTextColor(color)
        if (bold) typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
    }

    /** A titled card; its content goes into what this returns. */
    private fun card(title: String): LinearLayout {
        page.addView(label(title, 13f, ACCENT, true).apply { setPadding(dp(8), dp(22), dp(8), dp(8)) })
        val card = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = shape(CARD, 20)
            setPadding(dp(6), dp(6), dp(6), dp(6))
        }
        page.addView(card, LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
        return card
    }

    private fun row(into: LinearLayout, click: (() -> Unit)? = null) = LinearLayout(this).apply {
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = dp(52)
        setPadding(dp(12), dp(8), dp(12), dp(8))
        if (click != null) {
            background = touchable(CARD, 14)
            setOnClickListener { click() }
        }
        into.addView(this, LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
    }

    /** A title with an optional line under it, taking the free width of a row. */
    private fun words(into: LinearLayout, title: String, hint: String = "", start: Int = 0) {
        val column = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        column.addView(label(title, 16f))
        if (hint.isNotEmpty()) column.addView(label(hint, 13f, FAINT))
        into.addView(column, LinearLayout.LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f).apply {
            leftMargin = dp(start)
            rightMargin = dp(8)
        })
    }

    private fun pill(value: String, click: () -> Unit) = label(value, 14f, TEXT, true).apply {
        gravity = Gravity.CENTER
        minHeight = dp(44)
        minWidth = dp(88)
        setPadding(dp(16), 0, dp(16), 0)
        background = touchable(RAISED, 22)
        isClickable = true
        isFocusable = true
        setOnClickListener { click() }
    }

    private fun step(into: LinearLayout, title: String, hint: String, done: () -> Boolean, act: () -> Unit) {
        val row = row(into, act)
        val badge = label("", 14f, TEXT, true).apply { gravity = Gravity.CENTER }
        row.addView(badge, dp(30), dp(30))
        words(row, title, hint, 14)
        steps.add(Step(badge, steps.size + 1, done))
    }

    private fun toggle(into: LinearLayout, title: String, key: String, start: Boolean, hint: String = "",
        changed: () -> Unit = {}) {
        val switch = Switch(this).apply {
            contentDescription = title
            isChecked = Models.prefs(context).getBoolean(key, start)
            if (Build.VERSION.SDK_INT >= 23) {
                val on = arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf())
                thumbTintList = ColorStateList(on, intArrayOf(ACCENT, 0xFFB9BCC6.toInt()))
                trackTintList = ColorStateList(on, intArrayOf(ACCENT, FAINT))
            }
            setOnCheckedChangeListener { _, value ->
                Models.prefs(context).edit().putBoolean(key, value).apply()
                changed()
            }
        }
        // the whole row is the switch's touch target
        val row = row(into) { switch.toggle() }
        words(row, title, hint)
        row.addView(switch)
    }

    override fun onCreate(saved: Bundle?) {
        super.onCreate(saved)
        page = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(14), dp(12), dp(14), dp(32))
            // takes the first focus, so the page opens at the top and no keyboard pops up
            isFocusableInTouchMode = true
        }
        val scroll = ScrollView(this).apply {
            fitsSystemWindows = true
            setBackgroundColor(BACK)
            addView(page)
        }
        page.addView(PanelView(this, null) {})
        page.addView(label("Dictagram", 30f, TEXT, true).apply { setPadding(dp(8), dp(8), dp(8), 0) })
        page.addView(label("A private keyboard with offline dictation.", 14f, FAINT)
            .apply { setPadding(dp(8), dp(2), dp(8), 0) })
        status = label("", 14f, ACCENT).apply { setPadding(dp(8), dp(8), dp(8), 0) }
        page.addView(status)

        val setup = card("Get started")
        lateinit var languages: LinearLayout
        step(setup, "Turn on the keyboard", "In Android's keyboard list", ::enabled) {
            startActivity(Intent(Settings.ACTION_INPUT_METHOD_SETTINGS))
        }
        step(setup, "Switch to Dictagram", "Choose it as the current keyboard", ::current) {
            (getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager).showInputMethodPicker()
        }
        step(setup, "Allow the microphone", "Used only while you dictate", ::microphone) {
            if (Build.VERSION.SDK_INT >= 23) requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), 1)
        }
        step(setup, "Download a language", "Once, about 30–40 MB", { Models.ready(this) }) {
            scroll.smoothScrollTo(0, languages.top)
        }
        if (Build.VERSION.SDK_INT >= 26) {
            step(setup, "Allow updates to install", "So Dictagram can update itself", { Updater.allowed(this) }) {
                startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:$packageName")))
            }
        }

        val field = EditText(this).apply {
            hint = "Try it here"
            setTextColor(TEXT)
            setHintTextColor(FAINT)
            background = shape(CARD, 20)
            setPadding(dp(18), dp(16), dp(18), dp(16))
        }
        page.addView(field, LinearLayout.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
            .apply { topMargin = dp(16) })

        val look = card("Look and feel")
        val choice = row(look)
        for ((id, name) in listOf("dark" to "Dictagram", "light" to "Light", "phone" to "As phone")) {
            val pill = pill(name) {
                Models.prefs(this).edit().putString("theme", id).apply()
                paintThemes()
            }
            pill.minWidth = 0
            choice.addView(pill, LinearLayout.LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f)
                .apply { setMargins(dp(3), 0, dp(3), 0) })
            themes.add(id to pill)
        }
        paintThemes()
        toggle(look, "Animations", "animations", true, "Off also when the phone's animations are off")
        toggle(look, "Number row", "numbers", false)
        toggle(look, "Arrow keys", "arrows", true)
        toggle(look, "Key pop-ups", "popups", true)
        toggle(look, "Vibrate on key press", "haptics", true)
        toggle(look, "Key sound", "sound", false)
        toggle(look, "Double space types a period", "quickPeriod", true)

        languages = card("Dictation")
        val spoken = row(languages)
        words(spoken, "Speech language", "Tap to change")
        speech = pill("") {
            Models.nextLanguage(this)
            refresh()
        }
        spoken.addView(speech)
        for (pack in Models.languagePacks) {
            val row = row(languages)
            words(row, Models.label(pack), "${pack.size / 1_000_000} MB")
            val action = pill("") {
                if (Models.has(this, pack)) Models.delete(this, pack) else Models.download(this, pack)
                refresh()
            }
            row.addView(action)
            packRows.add(pack to action)
        }

        val translate = card("Translation")
        val into = row(translate)
        words(into, "Translate dictation to", "On this phone, nothing is sent")
        translateTo = pill("") { pickTarget() }
        into.addView(translateTo)
        val files = row(translate)
        translatePacks = files
        translateNote = label("", 13f, FAINT)
        files.addView(translateNote, LinearLayout.LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f))
        translateGet = pill("") {
            Translation.download(this, Translation.target(this))
            refresh()
        }
        files.addView(translateGet)
        toggle(translate, "Type the original too", "keepOriginal", false)
        toggle(translate, "Translate while I speak", "livePreview", true, "Small phones translate when you finish")

        val privacy = card("Privacy")
        for (line in listOf(
            "Speech is recognized and translated on this phone. Audio is never saved or sent.",
            "No accounts, no ads, no analytics.",
            "The internet is used only to download models and updates.",
            "In password fields there is no dictation, translation or key pop-up.",
            "The app's data is left out of backups and phone-to-phone copies.",
        )) {
            words(row(privacy), line)
        }
        val forget = row(privacy) {
            Models.prefs(this).edit().remove("emoji_recent").apply()
            Toast.makeText(this, "Recent emoji cleared", Toast.LENGTH_SHORT).show()
        }
        words(forget, "Clear recent emoji")

        val updates = card("Updates · version ${Updater.version(this)}")
        toggle(updates, "Update automatically", "autoUpdate", true, "Looks once a day") { Updater.schedule(this) }
        val check = row(updates)
        news = label("", 13f, FAINT)
        check.addView(news, LinearLayout.LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f))
        updateButton = pill("Check now") {
            val app = applicationContext
            val update = Updater.found
            Updater.status = if (update == null) "Checking" else "Starting the download"
            Thread { if (update == null) Updater.check(app) else Updater.install(app, update) }.start()
        }
        check.addView(updateButton)

        setContentView(scroll)
        window.statusBarColor = BACK
        window.navigationBarColor = BACK
        val trying = intent.getBooleanExtra("try", false)
        if (trying) field.requestFocus()
        // resize, not pan: panning slides the page's title under the status bar
        window.setSoftInputMode(
            WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE or
                if (trying) WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE
                else WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_HIDDEN
        )
        Updater.schedule(this)
        if (saved == null && Updater.auto(this)) {
            val app = applicationContext
            Thread { Updater.check(app) }.start()
        }
    }

    override fun onResume() {
        super.onResume()
        Updater.watching = true
        tick.run()
    }

    override fun onPause() {
        Updater.watching = false
        ui.removeCallbacks(tick)
        super.onPause()
    }

    private fun enabled() = (getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager)
        .enabledInputMethodList.any { it.packageName == packageName }

    private fun current() = try {
        Settings.Secure.getString(contentResolver, Settings.Secure.DEFAULT_INPUT_METHOD)
            ?.startsWith("$packageName/") == true
    } catch (e: SecurityException) {
        false
    }

    private fun microphone() = Build.VERSION.SDK_INT < 23 ||
        checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

    private fun paintThemes() {
        val chosen = Models.prefs(this).getString("theme", "dark")
        for ((id, pill) in themes) pill.background = touchable(if (id == chosen) ACCENT else RAISED, 22)
    }

    private fun pickTarget() {
        val codes = listOf("") + Translation.languages
        val names = codes.map { if (it.isEmpty()) "Off" else Models.name(it) }
        AlertDialog.Builder(this)
            .setTitle("Translate to")
            .setItems(names.toTypedArray()) { _, i ->
                Translation.choose(this, codes[i])
                refresh()
            }
            .show()
    }

    /** Only a real change is set: the page is redrawn twice a second while open. */
    private fun TextView.show(value: String) {
        if (text.toString() != value) text = value
    }

    private fun refreshTranslation() {
        val target = Translation.target(this)
        translateTo.show(if (target.isEmpty()) "Off" else Models.name(target))
        translatePacks.visibility = if (target.isEmpty()) View.GONE else View.VISIBLE
        if (target.isEmpty()) return
        val percent = Translation.progress
        val missing = if (percent >= 0) emptyList() else Translation.missing(this, target)
        translateNote.show(when {
            percent >= 0 -> "Downloading $percent%"
            percent == Translation.FAILED -> "The download stopped"
            missing.isEmpty() -> "Ready"
            else -> "${(missing.sumOf { it.size } + 999_999) / 1_000_000} MB to download"
        })
        translateGet.visibility = if (percent < 0 && missing.isNotEmpty()) View.VISIBLE else View.GONE
        translateGet.show(if (percent == Translation.FAILED) "Retry" else "Download")
    }

    private fun refresh() {
        for (step in steps) {
            val done = step.done()
            if (step.shown == done) continue
            step.shown = done
            step.badge.text = if (done) "✓" else "${step.number}"
            step.badge.background = shape(if (done) ACCENT else RAISED, 15)
        }
        status.show(if (Models.ready(this)) "Ready to dictate" else "Download a language to start dictating")
        speech.show(Models.name(Models.prefs(this).getString("speech", "") ?: ""))
        news.show(Updater.status)
        updateButton.show(Updater.found?.let { "Install ${it.version}" } ?: "Check now")
        refreshTranslation()
        for ((pack, action) in packRows) {
            val percent = Models.progress[pack.name]
            val label = when {
                percent != null && percent >= 0 -> "$percent%"
                Models.has(this, pack) -> "Remove"
                percent != null -> "Retry"
                else -> "Download"
            }
            if (action.text.toString() != label) action.text = label
            action.isEnabled = percent == null || percent < 0
        }
    }
}
