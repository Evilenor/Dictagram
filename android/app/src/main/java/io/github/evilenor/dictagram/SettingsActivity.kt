package io.github.evilenor.dictagram

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Rect
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.Editable
import android.text.TextWatcher
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import android.view.animation.OvershootInterpolator
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

/**
 * The app's window, laid out like the desktop one: the icon and the section's name on top, the
 * section's cards, and the sections themselves in a bar (a side rail on wide screens).
 * Plain views and no libraries, so the APK stays small.
 */
class SettingsActivity : Activity() {
    private class Section(val id: String, val name: String, val short: String, val icon: String)

    companion object {
        const val PICK_FILE = 1
        const val SAVE_FILE = 2
        const val SAVE_HISTORY = 3
        const val SAVE_AUDIO = 4
        private val SECTIONS = listOf(
            Section("dictation", "Dictation", "Dictate", "mic"),
            Section("keyboard", "Keyboard", "Keyboard", "keyboard"),
            Section("translate", "Translate", "Translate", "translate"),
            Section("transcribe", "Transcribe", "Files", "file"),
            Section("languages", "Models", "Models", "globe"),
            Section("history", "History", "History", "clock"),
            Section("about", "About", "About", "info"),
        )
    }

    lateinit var ui: Ui
        private set
    /** run twice a second while the window is open: download percent, steps, job progress */
    val live = ArrayList<() -> Unit>()
    /** opened to try the keyboard: its field takes the focus */
    var trying = false
    /** the first-run setup, see Wizard.kt */
    var wizard = false
    /** the History card that is open (its key), "" when all are folded */
    var historyOpen = ""
    /** a text being kept by hand on the Pinned page: it outlives the redraw that leaving the app brings */
    var pinText = ""
    var pinCut = ""
    private var section = "dictation"
    private val tabs = HashMap<String, Int>()
    private lateinit var root: LinearLayout
    private lateinit var scroll: ScrollView
    private lateinit var content: LinearLayout
    private lateinit var heading: TextView
    private lateinit var nav: LinearLayout
    private var wide = false
    private val handler = Handler(Looper.getMainLooper())
    private val tick = object : Runnable {
        override fun run() {
            for (update in live.toList()) update()
            handler.postDelayed(this, 500)
        }
    }

    val tab get() = tabs[section] ?: 0

    override fun onCreate(saved: Bundle?) {
        super.onCreate(saved)
        ui = Ui(this)
        section = saved?.getString("page") ?: intent.getStringExtra("page") ?: "dictation"
        tabs[section] = saved?.getInt("tab") ?: intent.getIntExtra("tab", 0)
        pinText = saved?.getString("pinText").orEmpty()
        pinCut = saved?.getString("pinCut").orEmpty()
        trying = intent.getBooleanExtra("try", false)
        // the last file's words, if Android closed the app since they were read
        Transcriber.restore(this)
        saved?.getString("saving")?.let { Transcriber.saving = it }
        wizard = !Models.prefs(this).getBoolean("wizardDone", false) && !trying &&
            !intent.hasExtra("page") && intent.action != Intent.ACTION_SEND
        window.statusBarColor = Palette.GLOW
        window.setBackgroundDrawable(android.graphics.drawable.ColorDrawable(Palette.WINDOW))
        window.navigationBarColor = Palette.WINDOW
        window.setSoftInputMode(
            WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE or
                if (trying) WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE
                else WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_HIDDEN
        )
        Tongue.load(this)
        build()
        if (saved == null) take(intent)
        Updater.schedule(this)
        if (saved == null && Updater.auto(this)) {
            val app = applicationContext
            Thread { Updater.check(app) }.start()
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        trying = intent.getBooleanExtra("try", false)
        val page = intent.getStringExtra("page")
        if (page != null) tabs[page] = intent.getIntExtra("tab", 0)
        if (trying || page != null || intent.action == Intent.ACTION_SEND) wizard = false
        show(page ?: section)
        take(intent)
    }

    /** A sound or video file shared from another app goes straight to Transcribe. */
    private fun take(intent: Intent) {
        if (intent.action != Intent.ACTION_SEND) return
        @Suppress("DEPRECATION")
        val uri = intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM) ?: return
        intent.action = null
        chosen(uri)
    }

    private fun chosen(uri: Uri) {
        if (!Transcriber.fixed) return open(uri)
        go("transcribe")
        confirm(Tongue.format("The lines you fixed in %s will be lost. Open the other file?", Transcriber.name),
            "Open") { open(uri) }
    }

    private fun open(uri: Uri) {
        if (!Transcriber.choose(this, uri)) toast(Tongue.format("Still working on %s. Stop it first.", Transcriber.name))
        go("transcribe")
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        val uri = data?.data ?: return
        if (resultCode != RESULT_OK) return
        if (requestCode == PICK_FILE) chosen(uri)
        // empty when Android restarted the app while the save window was open
        if (requestCode == SAVE_FILE) {
            if (Transcriber.words.isEmpty()) toast("Not saved: the transcript is gone. Transcribe the file again.")
            else Transcriber.write(this, uri)
        }
        if (requestCode == SAVE_AUDIO) saveAudio(uri)
        if (requestCode == SAVE_HISTORY) {
            val text = History.all(this).joinToString("\n\n") { it.text }
            try {
                contentResolver.openOutputStream(uri)?.use { it.write(text.toByteArray()) }
            } catch (e: java.io.IOException) {
                toast(Tongue.format("Not saved: %s", e.message.orEmpty()))
            }
        }
    }

    /** Copies the recording chosen on a History card to where the person wants it. */
    private fun saveAudio(uri: Uri) {
        // empty when the process was restarted while the file window was open
        val name = History.saving
        val from = java.io.File(History.recordings(this), name)
        val app = applicationContext
        Thread {
            val why = try {
                if (name.isEmpty() || !from.isFile) "the recording is gone"
                else app.contentResolver.openOutputStream(uri)?.use { out ->
                    from.inputStream().use { it.copyTo(out) }
                    ""
                } ?: "the file could not be opened"
            } catch (e: java.io.IOException) {
                e.message ?: "writing failed"
            } catch (e: SecurityException) {
                e.message ?: "writing was refused"
            }
            runOnUiThread { toast(if (why.isEmpty()) "Saved" else Tongue.format("Not saved: %s", Tongue.tr(why))) }
        }.start()
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, results)
        redraw()
    }

    override fun onSaveInstanceState(out: Bundle) {
        super.onSaveInstanceState(out)
        out.putString("page", section)
        out.putInt("tab", tab)
        out.putString("pinText", pinText)
        out.putString("pinCut", pinCut)
        // the format picked in the save window, should Android restart the app under it
        out.putString("saving", Transcriber.saving)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        // turning the phone keeps the place on the page
        val y = scroll.scrollY
        build()
        scroll.post { scroll.scrollTo(0, y) }
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        // an open History card folds first, then the way leads home, then out
        if (section == "history" && historyOpen.isNotEmpty()) {
            historyOpen = ""
            Player.stop()
            redraw()
        } else if (section == "pins") go("keyboard", 4)
        else if (section != "dictation") show("dictation")
        else @Suppress("DEPRECATION") super.onBackPressed()
    }

    override fun onResume() {
        super.onResume()
        Updater.watching = true
        redraw() // a step may have been done in Android's own settings
        tick.run()
    }

    override fun onDestroy() {
        Player.stop()
        super.onDestroy()
    }

    override fun onPause() {
        Player.pause()
        Updater.watching = false
        handler.removeCallbacks(tick)
        super.onPause()
    }

    private fun build() {
        wide = resources.configuration.screenWidthDp >= 600
        root = ui.column().apply {
            orientation = if (wide) LinearLayout.HORIZONTAL else LinearLayout.VERTICAL
            background = android.graphics.drawable.GradientDrawable(android.graphics.drawable.GradientDrawable.Orientation.TOP_BOTTOM, intArrayOf(Palette.GLOW, Palette.WINDOW, Palette.WINDOW, Palette.WINDOW))
            @Suppress("DEPRECATION")
            setOnApplyWindowInsetsListener { view, insets ->
                view.setPadding(insets.systemWindowInsetLeft, insets.systemWindowInsetTop,
                    insets.systemWindowInsetRight, insets.systemWindowInsetBottom)
                insets
            }
        }
        val main = ui.column()
        // on a tablet, or a phone on its side, the rows stop widening: a setting stays one short line to read
        val across = resources.configuration.screenWidthDp - if (wide) 94 else 0
        val side = maxOf(14, (across - 620) / 2)
        val header = ui.line().apply { setPadding(ui.dp(side + 2), ui.dp(16), ui.dp(side + 2), ui.dp(10)) }
        header.addView(ImageView(this).apply {
            setImageResource(R.drawable.icon)
            contentDescription = "Dictagram"
        }, ui.dp(40), ui.dp(40))
        heading = ui.label("", 28f, Palette.TEXT).apply {
            typeface = android.graphics.Typeface.create("sans-serif", android.graphics.Typeface.BOLD)
            maxLines = 1
        }
        header.addView(heading, LinearLayout.LayoutParams(-2, -2).apply { marginStart = ui.dp(14) })
        main.addView(header, -1, -2)
        content = ui.column().apply {
            setPadding(ui.dp(side), ui.dp(4), ui.dp(side), ui.dp(28))
            // takes the first focus, so a page opens at the top and no keyboard pops up
            isFocusableInTouchMode = true
        }
        // what scrolls under the header or the tabs fades out instead of being cut
        scroll = ScrollView(this).apply {
            addView(content)
            isVerticalFadingEdgeEnabled = true
            setFadingEdgeLength(ui.dp(20))
        }
        main.addView(scroll, LinearLayout.LayoutParams(-1, 0, 1f))
        nav = ui.column().apply {
            orientation = if (wide) LinearLayout.VERTICAL else LinearLayout.HORIZONTAL
            background = ui.shape(Palette.CARD, 34, Palette.EDGE)
            setPadding(ui.dp(6), ui.dp(6), ui.dp(6), ui.dp(6))
            gravity = Gravity.CENTER
        }
        if (wide) {
            root.addView(nav, LinearLayout.LayoutParams(ui.dp(84), -2).apply { setMargins(ui.dp(10), ui.dp(12), 0, 0) })
            root.addView(main, LinearLayout.LayoutParams(0, -1, 1f))
        } else {
            root.addView(main, LinearLayout.LayoutParams(-1, 0, 1f))
            root.addView(nav, LinearLayout.LayoutParams(-1, -2).apply {
                setMargins(ui.dp(8), ui.dp(4), ui.dp(8), ui.dp(8))
            })
        }
        // the chosen language's direction, which need not be the phone's
        root.layoutDirection = if (Tongue.rtl) View.LAYOUT_DIRECTION_RTL else View.LAYOUT_DIRECTION_LTR
        setContentView(root)
        // the section bar steps aside while the keyboard is up, to leave the page its room
        val seen = Rect()
        root.viewTreeObserver.addOnGlobalLayoutListener {
            root.getWindowVisibleDisplayFrame(seen)
            val typing = root.rootView.height - seen.bottom > ui.dp(180)
            val want = if (wizard || typing && !wide) View.GONE else View.VISIBLE
            if (nav.visibility != want) nav.visibility = want
        }
        show(section)
    }

    private fun paintNav(moved: Boolean) {
        nav.removeAllViews()
        for (item in SECTIONS) {
            val on = item.id == section || item.id == "keyboard" && section == "pins"
            val cell = ui.column().apply {
                gravity = Gravity.CENTER
                contentDescription = Tongue.tr(item.name)
                setPadding(ui.dp(2), 0, ui.dp(2), 0)
                Motion.press(this, 0.88f)
                setOnClickListener { go(item.id, tabs[item.id] ?: 0) }
            }
            val mark = IconView(this, item.icon, if (on) -1 else Palette.GREY, 22).apply {
                background = if (on) ui.blue(24) else null
            }
            // the pill opens out under the section just chosen
            if (on && moved && Motion.on(this)) {
                mark.drawOn()
                mark.scaleX = 0.55f
                mark.animate().scaleX(1f).setDuration(260).setInterpolator(OvershootInterpolator(2f)).start()
            }
            cell.addView(mark, -1, ui.dp(48))
            if (wide) nav.addView(cell, LinearLayout.LayoutParams(-1, ui.dp(52)))
            else nav.addView(cell, LinearLayout.LayoutParams(0, -2, 1f))
        }
    }

    fun show(id: String) {
        val moved = id != section
        section = id
        // a recording plays only while its page is open
        if (id != "history") Player.stop()
        live.clear()
        content.removeAllViews()
        heading.text = Tongue.tr(if (wizard) "Setup" else if (id == "pins") "Pinned"
            else SECTIONS.firstOrNull { it.id == id }?.name ?: "Dictation")
        paintNav(moved)
        when (if (wizard) "wizard" else id) {
            "wizard" -> wizardPage(content)
            "keyboard" -> keyboardPage(content)
            "translate" -> translatePage(content)
            "transcribe" -> transcribePage(content)
            "languages" -> languagesPage(content)
            "history" -> historyPage(content)
            "pins" -> pinsPage(content)
            "about" -> aboutPage(content)
            else -> dictationPage(content)
        }
        if (moved) {
            scroll.scrollTo(0, 0)
            Motion.enter(content, ui.dp(14).toFloat())
        }
        for (update in live.toList()) update()
    }

    /** The same page again, where it was scrolled to. */
    fun redraw() {
        val y = scroll.scrollY
        show(section)
        scroll.post { scroll.scrollTo(0, y) }
    }

    fun go(id: String, at: Int = 0) {
        tabs[id] = at
        show(id)
    }

    fun openTab(at: Int) {
        tabs[section] = at
        redraw()
    }

    /** what is in the try-out field, which every redraw of the page makes anew */
    private var tried = ""

    /** The field for trying the keyboard out. */
    fun tryField(into: LinearLayout) {
        val field: EditText = ui.field("Try the keyboard here")
        field.setText(tried)
        field.setSelection(field.length())
        field.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
            override fun afterTextChanged(s: Editable?) {
                tried = s?.toString().orEmpty()
            }
        })
        ui.add(into, field, 12)
        if (trying) {
            field.requestFocus()
            field.postDelayed({
                (getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager).showSoftInput(field, 0)
            }, 300)
        }
    }

    fun open(url: String) {
        try {
            startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
        } catch (e: android.content.ActivityNotFoundException) {
            android.widget.Toast.makeText(this, url, android.widget.Toast.LENGTH_LONG).show()
        }
    }
}
