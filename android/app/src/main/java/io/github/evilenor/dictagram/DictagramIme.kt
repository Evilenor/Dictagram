package io.github.evilenor.dictagram

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.content.pm.PackageManager
import android.os.SystemClock
import android.inputmethodservice.InputMethodService
import android.os.Build
import android.text.InputType
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup.LayoutParams
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.ExtractedTextRequest
import android.widget.LinearLayout
import android.widget.Toast

class DictagramIme : InputMethodService() {
    companion object {
        /** the keyboard is on screen: not the moment to replace the app */
        @Volatile var visible = false
        /** settings the keys are built from */
        private val LOOK = setOf("theme", "numbers", "arrows", "popups", "haptics", "sound", "animations")
    }

    private lateinit var voice: Voice
    private var keys: KeyboardView? = null
    private var panel: PanelView? = null
    private var emoji: EmojiView? = null
    private var lastSpace = 0L
    /** where a slide from delete started, and the text before it */
    private var wordsEnd = -1
    private var wordsBefore: CharSequence = ""
    private var wordsPicked = 0
    private var root: View? = null
    /** a password, or a field that asks not to be learned from: nothing typed there is remembered */
    private var incognito = false

    /** settings changed while the keyboard is up are shown at once */
    private val changed = SharedPreferences.OnSharedPreferenceChangeListener { _, key ->
        if (key != null && key in LOOK) {
            keys?.reload()
            style()
        }
    }

    override fun onCreate() {
        super.onCreate()
        Models.prefs(this).registerOnSharedPreferenceChangeListener(changed)
        Updater.schedule(this)
        voice = Voice(this) { text ->
            if (text.isNotBlank()) currentInputConnection?.commitText("$text ", 1)
            showKeys()
        }
    }

    override fun onCreateInputView(): View {
        val keyboard = KeyboardView(this, ::key)
        val dictation = PanelView(this, voice, ::button).apply { visibility = View.GONE }
        val faces = EmojiView(this, ::key, ::showKeys) { !incognito }.apply { visibility = View.GONE }
        keys = keyboard
        panel = dictation
        emoji = faces
        return LinearLayout(this).apply {
            root = this
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Theme(context).back)
            addView(dictation, LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
            addView(keyboard, LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
            addView(faces, LayoutParams.MATCH_PARENT, 0)
            // Android 15 draws the keyboard behind the navigation bar
            @Suppress("DEPRECATION")
            setOnApplyWindowInsetsListener { view, insets ->
                view.setPadding(0, 0, 0, insets.systemWindowInsetBottom)
                insets
            }
        }
    }

    override fun onEvaluateFullscreenMode() = false

    override fun onStartInputView(info: EditorInfo, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        visible = true
        if (!restarting) {
            voice.cancel()
            showKeys()
            keys?.reload()
        }
        wordsEnd = -1
        keys?.secret = passwordField()
        incognito = passwordField() || info.imeOptions and EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING != 0
        style()
        keys?.enter = enterIcon(info)
        updateShift()
    }

    override fun onFinishInputView(finishingInput: Boolean) {
        visible = false
        voice.cancel()
        showKeys()
        super.onFinishInputView(finishingInput)
    }

    override fun onUpdateSelection(a: Int, b: Int, c: Int, d: Int, e: Int, f: Int) {
        super.onUpdateSelection(a, b, c, d, e, f)
        updateShift()
    }

    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        if (panel?.visibility != View.VISIBLE) voice.drop()
    }

    override fun onDestroy() {
        Models.prefs(this).unregisterOnSharedPreferenceChangeListener(changed)
        voice.release()
        super.onDestroy()
    }

    private fun updateShift() {
        val info = currentInputEditorInfo ?: return
        val caps = info.inputType != InputType.TYPE_NULL && (currentInputConnection?.getCursorCapsMode(info.inputType) ?: 0) != 0
        keys?.autoShift(caps)
    }

    /** The background and the navigation bar take the keyboard's color. */
    @Suppress("DEPRECATION")
    private fun style() {
        val theme = Theme(this)
        root?.setBackgroundColor(theme.back)
        val bars = window?.window ?: return
        // before Android 8 the bar's buttons stay white, so it cannot turn light
        bars.navigationBarColor = if (theme.dark || Build.VERSION.SDK_INT >= 26) theme.back else 0xFF000000.toInt()
        if (Build.VERSION.SDK_INT >= 26) {
            val light = View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR
            val flags = bars.decorView.systemUiVisibility
            bars.decorView.systemUiVisibility = if (theme.dark) flags and light.inv() else flags or light
        }
    }

    private fun rise(view: View?, dp: Int) {
        if (view != null) Motion.enter(view, dp * resources.displayMetrics.density)
    }

    private fun showKeys() {
        val away = keys?.visibility != View.VISIBLE
        panel?.visibility = View.GONE
        emoji?.visibility = View.GONE
        keys?.visibility = View.VISIBLE
        panel?.keepScreenOn = false
        if (away) rise(keys, 16)
    }

    private fun key(act: Act, text: String) {
        val input = currentInputConnection
        when (act) {
            Act.TEXT -> input?.commitText(text, 1)
            Act.SPACE -> space()
            Act.DELETE -> sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL)
            Act.ENTER -> sendKeyChar('\n')
            Act.LEFT -> sendDownUpKeyEvents(KeyEvent.KEYCODE_DPAD_LEFT)
            Act.RIGHT -> sendDownUpKeyEvents(KeyEvent.KEYCODE_DPAD_RIGHT)
            Act.UP -> sendDownUpKeyEvents(KeyEvent.KEYCODE_DPAD_UP)
            Act.DOWN -> sendDownUpKeyEvents(KeyEvent.KEYCODE_DPAD_DOWN)
            Act.SELECT_WORDS -> selectWords(text.toInt())
            Act.DELETE_SELECTED -> {
                if (wordsPicked > 0) input?.commitText("", 1)
                wordsEnd = -1
            }
            Act.EMOJI -> openEmoji()
            Act.PASTE -> paste()
            Act.MIC -> dictate()
            Act.SETTINGS -> settings()
            else -> {}
        }
    }

    /** A second space right after a word turns the first one into a period. */
    private fun space() {
        val input = currentInputConnection ?: return
        val now = SystemClock.uptimeMillis()
        val before = input.getTextBeforeCursor(2, 0)
        if (now - lastSpace < 700 && Models.prefs(this).getBoolean("quickPeriod", true) && !passwordField() &&
            before?.length == 2 && before[0].isLetterOrDigit() && before[1] == ' ') {
            input.deleteSurroundingText(1, 0)
            input.commitText(". ", 1)
            lastSpace = 0
        } else {
            input.commitText(" ", 1)
            lastSpace = now
        }
    }

    private fun selectWords(words: Int) {
        val input = currentInputConnection ?: return
        if (wordsEnd < 0) {
            val all = input.getExtractedText(ExtractedTextRequest(), 0) ?: return
            wordsEnd = all.startOffset + minOf(all.selectionStart, all.selectionEnd)
            wordsBefore = input.getTextBeforeCursor(1000, 0) ?: ""
        }
        wordsPicked = Layouts.wordsLength(wordsBefore, words)
        input.setSelection(maxOf(0, wordsEnd - wordsPicked), wordsEnd)
    }

    private fun openEmoji() {
        val keyboard = keys ?: return
        val faces = emoji ?: return
        faces.layoutParams = faces.layoutParams.apply { height = keyboard.height }
        faces.open("ABC")
        keyboard.visibility = View.GONE
        faces.visibility = View.VISIBLE
        rise(faces, 28)
    }

    private fun paste() {
        val clip = (getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).primaryClip
        val text = clip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(this)
        if (text.isNullOrEmpty()) tell("The clipboard is empty") else currentInputConnection?.commitText(text, 1)
    }

    private fun enterIcon(info: EditorInfo): String {
        if (info.imeOptions and EditorInfo.IME_FLAG_NO_ENTER_ACTION != 0) return "enter"
        return when (info.imeOptions and EditorInfo.IME_MASK_ACTION) {
            EditorInfo.IME_ACTION_SEARCH -> "search"
            EditorInfo.IME_ACTION_SEND -> "send"
            EditorInfo.IME_ACTION_DONE -> "done"
            EditorInfo.IME_ACTION_GO, EditorInfo.IME_ACTION_NEXT -> "go"
            else -> "enter"
        }
    }
    private fun passwordField(): Boolean {
        val type = currentInputEditorInfo?.inputType ?: return false
        val kind = type and InputType.TYPE_MASK_CLASS
        val variation = type and InputType.TYPE_MASK_VARIATION
        return (kind == InputType.TYPE_CLASS_TEXT && (variation == InputType.TYPE_TEXT_VARIATION_PASSWORD ||
            variation == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD || variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD)) ||
            (kind == InputType.TYPE_CLASS_NUMBER && variation == InputType.TYPE_NUMBER_VARIATION_PASSWORD)
    }

    private fun tell(text: String) = Toast.makeText(this, text, Toast.LENGTH_LONG).show()

    private fun dictate() {
        if (passwordField()) return tell("Dictation is off in password fields")
        if (checkCallingOrSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            tell("Allow the microphone first")
            return settings()
        }
        if (!Models.ready(this)) {
            tell("Download a language first")
            return settings()
        }
        keys?.visibility = View.GONE
        panel?.visibility = View.VISIBLE
        panel?.keepScreenOn = true
        rise(panel, 48)
        voice.start()
        panel?.invalidate()
    }

    /** The panel's buttons, in the order of overlay::Hit. */
    private fun button(which: Int) {
        when (which) {
            0 -> { voice.cancel(); showKeys(); settings() }
            1 -> Models.nextLanguage(this).let { voice.language(it); tell(Models.name(it)) }
            2 -> if (voice.message.isEmpty()) voice.finish() else { voice.cancel(); showKeys() }
            3 -> (getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager)
                .setPrimaryClip(ClipData.newPlainText("Dictagram", voice.text()))
            4 -> voice.paused = !voice.paused
            5 -> { voice.cancel(); showKeys() }
        }
    }

    private fun settings() {
        startActivity(Intent(this, SettingsActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }
}
