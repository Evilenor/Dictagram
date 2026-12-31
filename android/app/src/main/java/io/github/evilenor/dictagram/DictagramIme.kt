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
import android.view.inputmethod.InputMethodManager
import android.widget.LinearLayout
import android.widget.Toast

class DictagramIme : InputMethodService() {
    companion object {
        /** the keyboard is on screen: not the moment to replace the app */
        @Volatile var visible = false
        /** settings the keys are built from */
        private val LOOK = setOf("theme", "numbers", "arrows", "popups", "haptics", "sound", "animations",
            "keyHeight", "longPress", "autoCaps", "boards")
    }

    private lateinit var voice: Voice
    private lateinit var translator: Translator
    private var bar: TranslateBar? = null
    private var lastPreview = 0L
    /** counts every return to the keys: a translation that arrives late is dropped */
    private var turn = 0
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
        voice = Voice(this, ::preview, ::dictated)
        translator = Translator(this)
    }

    override fun onCreateInputView(): View {
        val keyboard = KeyboardView(this, ::key)
        val dictation = PanelView(this, voice, ::button).apply { visibility = View.GONE }
        val faces = EmojiView(this, ::key, ::showKeys) { !incognito }.apply { visibility = View.GONE }
        val translation = TranslateBar(this, ::nextTarget).apply { visibility = View.GONE }
        keys = keyboard
        panel = dictation
        emoji = faces
        bar = translation
        return LinearLayout(this).apply {
            root = this
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Theme(context).back)
            addView(dictation, LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
            addView(translation, LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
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
        translator.drop()
    }

    override fun onDestroy() {
        Models.prefs(this).unregisterOnSharedPreferenceChangeListener(changed)
        voice.release()
        translator.release()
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
        turn++
        panel?.visibility = View.GONE
        bar?.visibility = View.GONE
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
            Act.TRANSLATE -> translateTyped()
            Act.LANGUAGE -> (getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager).showInputMethodPicker()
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
        bar?.reset(targetName())
        bar?.visibility = View.VISIBLE
        rise(bar, 48)
        lastPreview = 0L
        voice.start()
        panel?.invalidate()
    }

    private fun targetName() = Translation.target(this).let { if (it.isEmpty()) "" else Models.name(it) }

    /** The bar's chip: off, then each language whose packs are on the phone. */
    private fun nextTarget() {
        val all = listOf("") + Translation.installed(this)
        if (all.size == 1) {
            voice.cancel()
            showKeys()
            tell("Choose a language to translate to")
            return settings()
        }
        Translation.choose(this, all[(all.indexOf(Translation.target(this)) + 1) % all.size])
        bar?.reset(targetName())
        lastPreview = 0L
        preview()
    }

    /** While the words are still coming, a strong phone already shows them translated. */
    private fun preview() {
        val from = voice.spoken
        val to = Translation.target(this)
        val now = SystemClock.uptimeMillis()
        if (translator.weak || voice.finishing || now - lastPreview < 900) return
        if (!Models.prefs(this).getBoolean("livePreview", true) || !Translation.ready(this, from, to)) return
        val text = voice.text()
        if (text.isBlank()) return
        lastPreview = now
        val at = turn
        translator.preview(from, to, text.takeLast(400)) { out ->
            if (at == turn && out != null && to == Translation.target(this)) bar?.show(out)
        }
    }

    /** The speaking is over: type it, translated if that was asked for. */
    private fun dictated(text: String, language: String) {
        val to = Translation.target(this)
        val from = language.ifEmpty { Languages.guess(text) }
        fun type(value: String) {
            currentInputConnection?.commitText("$value ", 1)
            // never from a password or incognito field
            if (!incognito) History.add(this, value, from)
            showKeys()
        }
        if (text.isBlank()) return showKeys()
        if (to.isEmpty() || to == from) return type(text)
        if (!Translation.ready(this, from, to)) {
            tell("Translation from ${Models.name(from)} is not downloaded yet")
            return type(text)
        }
        bar?.show("Translating\u2026")
        val at = turn
        translator.translate(from, to, text) { out ->
            if (at != turn) return@translate
            if (out.isNullOrBlank()) tell("Could not translate")
            type(when {
                out.isNullOrBlank() -> text
                Models.prefs(this).getBoolean("keepOriginal", false) -> "$text\n$out"
                else -> out
            })
        }
    }

    /** The toolbar's translate key: the selected text, or what is before the cursor, is replaced. */
    private fun translateTyped() {
        if (passwordField()) return tell("Translation is off in password fields")
        val input = currentInputConnection ?: return
        val selected = input.getSelectedText(0)?.toString().orEmpty()
        val text = selected.ifEmpty { input.getTextBeforeCursor(2000, 0)?.toString().orEmpty() }
        if (text.isBlank()) return tell("Type or select something to translate")
        val from = Languages.guess(text, Models.prefs(this).getString("speech", "") ?: "")
        val to = Languages.other(from, Translation.target(this))
        if (!Translation.ready(this, from, to)) {
            tell("Download the translation in settings first")
            return settings()
        }
        tell("Translating\u2026")
        val at = turn
        translator.translate(from, to, text.trim()) { out ->
            val now = currentInputConnection
            if (at != turn || now == null) return@translate
            if (out.isNullOrBlank()) return@translate tell("Could not translate")
            // the person may have gone on typing: then nothing is replaced
            val there = if (selected.isNotEmpty()) now.getSelectedText(0) else now.getTextBeforeCursor(text.length, 0)
            if (there?.toString() != text) return@translate tell("The text changed, nothing was replaced")
            now.beginBatchEdit()
            if (selected.isEmpty()) now.deleteSurroundingText(text.length, 0)
            now.commitText(out, 1)
            now.endBatchEdit()
        }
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
