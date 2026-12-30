package io.github.evilenor.dictagram

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.Intent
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
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Switch
import android.widget.TextView

class SettingsActivity : Activity() {
    private val ui = Handler(Looper.getMainLooper())
    private val rows = mutableListOf<Pair<Pack, Button>>()
    private lateinit var page: LinearLayout
    private lateinit var status: TextView
    private lateinit var news: TextView
    private lateinit var updateButton: Button
    private lateinit var allowButton: Button
    private val tick = object : Runnable {
        override fun run() {
            refresh()
            ui.postDelayed(this, 500)
        }
    }

    private fun dp(n: Int) = (n * resources.displayMetrics.density).toInt()

    private fun text(value: String, size: Float, color: Int = -1): TextView = TextView(this).apply {
        text = value
        textSize = size
        setTextColor(color)
        setPadding(dp(20), dp(10), dp(20), dp(4))
        page.addView(this)
    }

    private fun button(value: String, click: (Button) -> Unit): Button = Button(this).apply {
        text = value
        isAllCaps = false
        setOnClickListener { click(this) }
        page.addView(this, LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
    }

    private fun toggle(value: String, key: String, start: Boolean, changed: () -> Unit = {}): Switch = Switch(this).apply {
        text = value
        textSize = 16f
        isChecked = Models.prefs(context).getBoolean(key, start)
        setPadding(dp(20), dp(10), dp(20), dp(10))
        setOnCheckedChangeListener { _, on ->
            Models.prefs(context).edit().putBoolean(key, on).apply()
            changed()
        }
        page.addView(this, LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
    }

    override fun onCreate(saved: Bundle?) {
        super.onCreate(saved)
        page = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, dp(12), 0, dp(32))
            // takes the first focus, so the page opens at the top and no keyboard pops up
            isFocusableInTouchMode = true
        }
        page.addView(PanelView(this, null) {})
        val blue = 0xFF419CFF.toInt()
        val grey = 0xFF8E9198.toInt()
        text("Dictagram", 28f)
        text("Offline dictation keyboard. Your voice never leaves this phone; the internet is used only to download language models and to look for new versions on GitHub.", 14f, grey)
        status = text("", 14f, blue)
        button("1 · Turn on the keyboard") { startActivity(Intent(Settings.ACTION_INPUT_METHOD_SETTINGS)) }
        button("2 · Switch to Dictagram") {
            (getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager).showInputMethodPicker()
        }
        button("3 · Allow the microphone") {
            if (Build.VERSION.SDK_INT >= 23) requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), 1)
        }
        allowButton = button("4 · Allow updates to install") {
            if (Build.VERSION.SDK_INT >= 26) {
                startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:$packageName")))
            }
        }
        val field = EditText(this).apply { hint = "Try it here"; setPadding(dp(20), dp(16), dp(20), dp(16)) }
        page.addView(field, LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
        text("Keyboard", 18f, blue)
        toggle("Number row", "numbers", false)
        toggle("Arrow keys", "arrows", true)
        toggle("Key pop-ups", "popups", true)
        toggle("Key sound", "sound", false)
        toggle("Double space types a period", "quickPeriod", true)
        toggle("Vibrate on key press", "haptics", true)
        text("Speech language", 18f, blue)
        button(Models.name(Models.prefs(this).getString("speech", "") ?: "")) { it.text = Models.name(Models.nextLanguage(this)) }
        text("Language models (download once, about 30–40 MB each)", 18f, blue)
        for (pack in Models.languagePacks) {
            val row = LinearLayout(this).apply { gravity = Gravity.CENTER_VERTICAL; setPadding(dp(20), 0, dp(12), 0) }
            row.addView(TextView(this).apply {
                text = "${Models.label(pack)} · ${pack.size / 1_000_000} MB"
                textSize = 15f
                setTextColor(-1)
            }, LinearLayout.LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f))
            val action = Button(this).apply {
                isAllCaps = false
                setOnClickListener {
                    if (Models.has(context, pack)) Models.delete(context, pack) else Models.download(context, pack)
                    refresh()
                }
            }
            row.addView(action)
            page.addView(row)
            rows.add(pack to action)
        }
        text("Updates · version ${Updater.version(this)}", 18f, blue)
        toggle("Update automatically (looks once a day)", "autoUpdate", true) { Updater.schedule(this) }
        news = text("", 14f, grey)
        updateButton = button("Check for updates") {
            val app = applicationContext
            val update = Updater.found
            Updater.status = if (update == null) "Checking" else "Starting the download"
            Thread { if (update == null) Updater.check(app) else Updater.install(app, update) }.start()
        }
        setContentView(ScrollView(this).apply {
            fitsSystemWindows = true
            setBackgroundColor(0xFF0C0C0F.toInt())
            addView(page)
        })
        val trying = intent.getBooleanExtra("try", false)
        if (trying) field.requestFocus()
        window.setSoftInputMode(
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

    private fun refresh() {
        status.text = if (Models.ready(this)) "Ready to dictate" else "Download a language below to start dictating"
        allowButton.visibility = if (Updater.allowed(this)) View.GONE else View.VISIBLE
        news.text = Updater.status
        updateButton.text = Updater.found?.let { "Install version ${it.version}" } ?: "Check for updates"
        for ((pack, action) in rows) {
            val percent = Models.progress[pack.name]
            val label = when {
                percent != null && percent >= 0 -> "$percent%"
                Models.has(this, pack) -> "Remove"
                percent != null -> "Retry"
                else -> "Download"
            }
            if (action.text != label) action.text = label
            action.isEnabled = percent == null || percent < 0
        }
    }
}
