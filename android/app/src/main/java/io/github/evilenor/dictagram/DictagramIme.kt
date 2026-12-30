package io.github.evilenor.dictagram

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.inputmethodservice.InputMethodService
import android.text.InputType
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup.LayoutParams
import android.view.inputmethod.EditorInfo
import android.widget.LinearLayout
import android.widget.Toast

class DictagramIme : InputMethodService() {
    companion object {
        /** the keyboard is on screen: not the moment to replace the app */
        @Volatile var visible = false
    }

    private lateinit var voice: Voice
    private var keys: KeyboardView? = null
    private var panel: PanelView? = null

    override fun onCreate() {
        super.onCreate()
        Updater.schedule(this)
        voice = Voice(this) { text ->
            if (text.isNotBlank()) currentInputConnection?.commitText("$text ", 1)
            showKeys()
        }
    }

    override fun onCreateInputView(): View {
        val keyboard = KeyboardView(this, ::key)
        val dictation = PanelView(this, voice, ::button).apply { visibility = View.GONE }
        keys = keyboard
        panel = dictation
        return LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(0xFF0C0C0F.toInt())
            addView(dictation, LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
            addView(keyboard, LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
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
        voice.release()
        super.onDestroy()
    }

    private fun updateShift() {
        val info = currentInputEditorInfo ?: return
        val caps = info.inputType != InputType.TYPE_NULL && (currentInputConnection?.getCursorCapsMode(info.inputType) ?: 0) != 0
        keys?.autoShift(caps)
    }

    private fun showKeys() {
        panel?.visibility = View.GONE
        keys?.visibility = View.VISIBLE
        panel?.keepScreenOn = false
    }

    private fun key(act: Act, text: String) {
        when (act) {
            Act.TEXT -> currentInputConnection?.commitText(text, 1)
            Act.SPACE -> currentInputConnection?.commitText(" ", 1)
            Act.DELETE -> sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL)
            Act.ENTER -> sendKeyChar('\n')
            Act.LEFT -> sendDownUpKeyEvents(KeyEvent.KEYCODE_DPAD_LEFT)
            Act.RIGHT -> sendDownUpKeyEvents(KeyEvent.KEYCODE_DPAD_RIGHT)
            Act.UP -> sendDownUpKeyEvents(KeyEvent.KEYCODE_DPAD_UP)
            Act.DOWN -> sendDownUpKeyEvents(KeyEvent.KEYCODE_DPAD_DOWN)
            Act.MIC -> dictate()
            Act.SETTINGS -> settings()
            else -> {}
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
