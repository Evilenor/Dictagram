package io.github.evilenor.dictagram

import android.Manifest
import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.graphics.Outline
import android.content.pm.PackageManager
import android.os.SystemClock
import android.inputmethodservice.InputMethodService
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.text.InputType
import android.util.Log
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams
import android.view.ViewOutlineProvider
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputContentInfo
import android.view.inputmethod.ExtractedTextRequest
import android.view.inputmethod.InputMethodManager
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.Toast

class DictagramIme : InputMethodService() {
    companion object {
        /** the keyboard is on screen: not the moment to replace the app */
        @Volatile var visible = false
        /** settings the keys are built from */
        private val LOOK = setOf("theme", "numbers", "arrows", "popups", "haptics", "sound", "animations",
            "keyHeight", "longPress", "autoCaps", "boards", "swipe",
    "vibration", "keyVolume", "keyHints")
    }

    private lateinit var voice: Voice
    private lateinit var translator: Translator
    private var lastPreview = 0L
    /** counts every return to the keys: a translation that arrives late is dropped */
    private var turn = 0
    private var keys: KeyboardView? = null
    private var panel: PanelView? = null
    private var emoji: EmojiView? = null
    private var finder: EmojiFind? = null
    /** emoji are being searched: the keys write there */
    private val searching get() = finder?.visibility == View.VISIBLE
    /** the emoji offered above the keys for the word being typed */
    private var face: String? = null
    /** the typed shortcut and the pinned text offered for it */
    private var shortcut: Pair<String, Clip>? = null
    /** a field for words, where a shortcut means something */
    private var textual = false
    private var clips: ClipView? = null
    /** where the keyboard stands, and the handle a floating one is dragged by */
    private var ground: Ground? = null
    private var grip: Grip? = null
    private var stood = ""
    /** only the phone's current keyboard hears of copies made in other apps */
    private val copies = ClipboardManager.OnPrimaryClipChangedListener {
        // a copy made in a password or private field is not kept, and not offered
        if (incognito) Clips.skip(this) else Clips.copied(this)
        later()
    }
    private var lastSpace = 0L
    /** where a slide from delete started, and the text before it */
    private var wordsEnd = -1
    private var wordsBefore: CharSequence = ""
    private var wordsPicked = 0
    private var root: View? = null
    private var notice: Notice? = null
    /** a password, or a field that asks not to be learned from: nothing typed there is remembered */
    private var incognito = false
    /** this field takes offered words */
    private var offers = false
    /** an address or a search filter: nothing is corrected or learned there */
    private var careful = false
    private var selecting = false
    /** a picked word left a space behind: a sign takes its place, a space is already there */
    private var autoSpace = false
    /** the last correction (typed, put instead, what ended it), so that delete can take it back */
    private var fixed: Triple<String, String, String>? = null
    /** a word the person took back from the correction */
    private var kept = ""
    /** the Korean letter or syllable just written: the next letter may still join it */
    private var composed = ' '

    /** the word a swipe wrote, how it stands in the text, and everything the swipe may have meant */
    private class Swiped(val board: Board, val word: String, val text: String, val readings: List<String>)
    private var swiped: Swiped? = null
    private val main = Handler(Looper.getMainLooper())
    private val refresh = Runnable { offer() }

    /** settings changed while the keyboard is up are shown at once */
    private val changed = SharedPreferences.OnSharedPreferenceChangeListener { _, key ->
        // moving the keys aside must not reset the page of symbols or the offered words, as a reload would
        if (key == "floating") stand()
        else if (key == "oneHand") keys?.dock()
        // the popup's room over the toolbar grows and shrinks with it
        else if (key == "panelSize") panel?.let { popup ->
            (popup.layoutParams as? ViewGroup.MarginLayoutParams)?.bottomMargin = -popup.overlap
            popup.requestLayout()
        }
        else if (key != null && key in LOOK) {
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
        clipboard().addPrimaryClipChangedListener(copies)
    }

    private fun clipboard() = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager

    override fun onCreateInputView(): View {
        val keyboard = KeyboardView(this, ::key)
        keyboard.switched = {
            if (searching) finder?.language(keyboard.typing)
            later()
        }
        keyboard.glided = ::glide
        val dictation = PanelView(this, voice, ::button).apply { visibility = View.GONE }
        val faces = EmojiView(this, ::key, ::backToKeys, ::findEmoji) { !incognito }.apply { visibility = View.GONE }
        val search = EmojiFind(this, {
            currentInputConnection?.commitText(it, 1)
            Log.i("Dictagram", "emoji search: picked")
        }, ::openEmoji) { !incognito }.apply { visibility = View.GONE }
        finder = search
        val copied = ClipView(this, { if (it.pic) insertPicture(it) else insert(it.text) }, ::backToKeys,
            { settings("pins") }).apply { visibility = View.GONE }
        keys = keyboard
        panel = dictation
        emoji = faces
        clips = copied
        val handle = Grip(this, { ground }) { Models.prefs(this).edit().putBoolean("floating", false).apply() }
            .apply { visibility = View.GONE }
        grip = handle
        val body = Shell(this).apply {
            root = this
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Theme(context).back)
            addView(search, LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
            addView(keyboard, LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
            addView(faces, LayoutParams.MATCH_PARENT, 0)
            addView(copied, LayoutParams.MATCH_PARENT, 0)
            addView(handle, LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
            // Android 15 draws the keyboard behind the navigation bar
            @Suppress("DEPRECATION")
            setOnApplyWindowInsetsListener { view, insets ->
                // a floating keyboard stands clear of the system bars by where it is put
                view.setPadding(0, 0, 0, if (ground?.afloat == true) 0 else insets.systemWindowInsetBottom)
                insets
            }
        }
        // the popup floats above the keys, which stay as they are; only the empty room under its bar
        // reaches down over the toolbar. The app behind is not pushed up for it
        dictation.elevation = 1f   // drawn, and touched, before the keys under it
        // a notice lies over the toolbar, and while it is there above the popup's empty room too
        val top = FrameLayout(this)
        val card = Notice(this) { up -> top.elevation = if (up) 2 * resources.displayMetrics.density else 0f }
        notice = card
        val edge = (6 * resources.displayMetrics.density).toInt()
        top.addView(body, FrameLayout.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT))
        top.addView(card, FrameLayout.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
            .apply { setMargins(edge, edge / 2, edge, 0) })
        val sheet = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            clipChildren = false
            addView(dictation, LinearLayout.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
                .apply { bottomMargin = -dictation.overlap })
            addView(top, LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
        }
        return Ground(this, sheet).also {
            ground = it
            it.addView(sheet, FrameLayout.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT))
        }
    }

    /** The app ends where the keys begin; of the popup above them, only what is drawn takes touches. */
    override fun onComputeInsets(out: Insets) {
        super.onComputeInsets(out)
        val keyboard = root ?: return
        val whole = keyboard.parent as? View ?: return
        if (!isInputViewShown) {
            // the default would count the whole tall window as keyboard
            out.contentTopInsets = whole.rootView.height
            out.visibleTopInsets = out.contentTopInsets
            return
        }
        val at = IntArray(2)
        keyboard.getLocationInWindow(at)
        val left = at[0]
        val bottom = at[1] + keyboard.height
        // floating, the app gives up no height to the keyboard at all
        val away = ground?.afloat == true
        out.contentTopInsets = if (away) whole.rootView.height else at[1]
        // the popup floats: an app must neither resize nor scroll for it, so it sees only the keys
        out.visibleTopInsets = out.contentTopInsets
        var top = at[1]
        val popup = panel
        if (popup != null && popup.visibility == View.VISIBLE) {
            popup.getLocationInWindow(at)
            top = minOf(top, at[1] + popup.reach)
        }
        out.touchableInsets = Insets.TOUCHABLE_INSETS_REGION
        if (away) {
            out.touchableRegion.set(left, top, left + keyboard.width, bottom)
            report()
        } else out.touchableRegion.set(0, top, whole.rootView.width, whole.rootView.height)
    }

    override fun onEvaluateFullscreenMode() = false

    override fun updateFullscreenMode() {
        super.updateFullscreenMode()
        fit()
    }

    /**
     * The window and all down to the ground cover the screen, floating or not: a window that grows when the popup
     * opens can tell the app behind a wrong height for a frame, and leave its page scrolled.
     */
    private fun fit() {
        val ground = ground ?: return
        val dialog = window?.window ?: return
        val tall = LayoutParams.MATCH_PARENT
        if (dialog.attributes.height != tall) dialog.setLayout(LayoutParams.MATCH_PARENT, tall)
        listOf(dialog.findViewById<View>(android.R.id.inputArea), ground).forEach { view ->
            val params = view?.layoutParams ?: return@forEach
            if (params.height != tall) {
                params.height = tall
                view.layoutParams = params
            }
        }
    }

    /** Puts the keyboard where the settings want it: along the bottom, or floating where it was last left. */
    private fun stand() {
        val ground = ground ?: return
        val body = root ?: return
        val on = Models.prefs(this).getBoolean("floating", false)
        if (ground.afloat == on) return
        backToKeys()
        ground.afloat = on
        val dp = resources.displayMetrics.density
        body.outlineProvider = if (!on) ViewOutlineProvider.BACKGROUND else object : ViewOutlineProvider() {
            override fun getOutline(view: View, outline: Outline) =
                outline.setRoundRect(0, 0, view.width, view.height, 16 * dp)
        }
        body.clipToOutline = on
        body.elevation = if (on) 8 * dp else 0f
        // the floating sheet's shadow reaches past it
        (body.parent as? ViewGroup)?.clipChildren = !on
        notice?.elevation = if (on) 9 * dp else 0f
        grip?.visibility = if (on) View.VISIBLE else View.GONE
        keys?.reload()
        updateShift()
        style()
        body.requestApplyInsets()
    }

    /** for the emulator test, which taps a floating keyboard where it stands */
    private fun report() {
        val view = keys ?: return
        if (ground?.dragging == true || !view.isShown) return
        val at = IntArray(2)
        view.getLocationOnScreen(at)
        val now = "floating left=${at[0]} top=${at[1]} wide=${view.width} high=${view.height}"
        if (now != stood) Log.i("Dictagram", now)
        stood = now
    }

    /** Something lies over the keys: Back puts that away first, and only the next Back the keyboard. */
    private fun covered() = panel?.visibility == View.VISIBLE || emoji?.visibility == View.VISIBLE ||
        clips?.visibility == View.VISIBLE || searching

    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean {
        if (keyCode == KeyEvent.KEYCODE_BACK && isInputViewShown && covered()) {
            event.startTracking()
            return true
        }
        return super.onKeyDown(keyCode, event)
    }

    override fun onKeyUp(keyCode: Int, event: KeyEvent): Boolean {
        if (keyCode == KeyEvent.KEYCODE_BACK && event.isTracking && !event.isCanceled && covered()) {
            // emoji and clipboard close over a dictation, which goes on; the next Back ends it
            if (searching) openEmoji()
            else if (emoji?.visibility == View.VISIBLE || clips?.visibility == View.VISIBLE) backToKeys()
            else {
                val spoke = voice.text().isNotBlank() && !incognito && History.on(this)
                voice.cancel(keep = true)
                showKeys()
                if (spoke) tell("Not typed. The words are in History.")
            }
            return true
        }
        return super.onKeyUp(keyCode, event)
    }

    override fun onStartInput(info: EditorInfo, restarting: Boolean) {
        super.onStartInput(info, restarting)
        // also for places with no keyboard: a copy made there must not stay under the last field's rule
        incognito = hidden(info)
        // what was said about the last field is not about this one
        if (!restarting) notice?.hide()
    }

    private fun hidden(info: EditorInfo) =
        passwordField() || info.imeOptions and EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING != 0

    override fun onStartInputView(info: EditorInfo, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        visible = true
        if (!restarting) {
            voice.cancel(keep = true)
            showKeys()
            keys?.reload()
        }
        wordsEnd = -1
        stand()
        fit()
        keys?.secret = passwordField()
        incognito = hidden(info)
        // expired copies leave the disk
        if (!restarting) Clips.all(this)
        val kind = info.inputType and InputType.TYPE_MASK_CLASS
        textual = kind == InputType.TYPE_CLASS_TEXT
        val variation = info.inputType and InputType.TYPE_MASK_VARIATION
        offers = kind == InputType.TYPE_CLASS_TEXT && !passwordField() &&
            info.inputType and InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS == 0 &&
            Models.prefs(this).getBoolean("suggestions", true)
        careful = variation == InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS ||
            variation == InputType.TYPE_TEXT_VARIATION_WEB_EMAIL_ADDRESS ||
            variation == InputType.TYPE_TEXT_VARIATION_URI || variation == InputType.TYPE_TEXT_VARIATION_FILTER
        selecting = info.initialSelStart != info.initialSelEnd
        autoSpace = false
        fixed = null
        composed = ' '
        kept = ""
        swiped = null
        later()
        style()
        keys?.enter = enterIcon(info)
        updateShift()
    }

    override fun onFinishInputView(finishingInput: Boolean) {
        visible = false
        voice.cancel(keep = true)
        showKeys()
        swiped?.let(::accept)
        swiped = null
        Dictionaries.save(this)
        super.onFinishInputView(finishingInput)
    }

    override fun onUpdateSelection(a: Int, b: Int, c: Int, d: Int, e: Int, f: Int) {
        super.onUpdateSelection(a, b, c, d, e, f)
        selecting = c != d
        updateShift()
        later()
    }

    private fun later() {
        main.removeCallbacks(refresh)
        main.post(refresh)
    }

    /** Fills the row above the keys from the text around the cursor. */
    private fun offer() {
        val keyboard = keys ?: return
        if (!visible || keyboard.visibility != View.VISIBLE) return
        // nothing of the app's text is offered over a search
        if (searching) return keyboard.suggest(emptyList())
        keyboard.copied = if (incognito) "" else Clips.offered()
        // a swipe cannot wait for its word list: it is read before the first stroke
        if (!passwordField() && Models.prefs(this).getBoolean("swipe", true))
            Dictionaries.lexicon(this, keyboard.typing, ::later)
        val found = words(keyboard.typing)
        keyboard.suggest(found, shortcut?.second?.text.orEmpty())
    }

    private fun words(board: Board): List<String> {
        val input = currentInputConnection
        face = null
        shortcut = null
        // after a swipe, its other readings stand above the keys, the written one in the middle
        swiped?.let { if (stands(it)) return it.readings }
        // a pinned text's shortcut offers it, in addresses too, never in a password or private field
        if (textual && !incognito && !selecting && input != null) {
            val at = input.getTextBeforeCursor(64, 0)
            if (at != null && input.getTextAfterCursor(1, 0).isNullOrBlank()) Clips.meant(this, at)?.let {
                shortcut = it
                return listOf(it.second.text)
            }
        }
        if (!offers || selecting || input == null || !Layouts.spaced(board.code)) return emptyList()
        val before = input.getTextBeforeCursor(64, 0) ?: return emptyList()
        val after = input.getTextAfterCursor(1, 0)
        // in the middle of a word there is nothing to complete
        if (!after.isNullOrEmpty() && Suggest.letter(after[0])) return emptyList()
        val typed = Suggest.word(before)
        if (typed.isEmpty()) {
            val previous = Suggest.previous(before)
            return if (previous.isEmpty()) emptyList()
            else named(board, previous, Dictionaries.learned(this).after(board.code, Suggest.low(board.code, previous)))
        }
        val lexicon = Dictionaries.lexicon(this, board, ::later)
        val found = Suggest.offer(lexicon, Dictionaries.learned(this), board.code, typed)
        // without a word list the toolbar stays unless there is something real to offer
        return named(board, typed, if (lexicon == null && found.size < 2) emptyList() else found)
    }

    /** The emoji a word names stands beside the offered words, once that language's emoji names are here. */
    private fun named(board: Board, word: String, words: List<String>): List<String> {
        if (careful || !Models.prefs(this).getBoolean("emojiOffer", true)) return words
        val all = Emojis.words(this, board.code, ::later)
        val meant = Emojis.meant(all, Suggest.low(board.code, word)) ?: return words
        val shown = Emojis.drawn(Emojis.toned(this, listOf(meant))).firstOrNull() ?: return words
        face = shown
        return words.take(2) + shown
    }

    private fun learn(board: Board, previous: String, word: String, times: Int = 1) {
        if (incognito || careful || !Layouts.spaced(board.code) || !Models.prefs(this).getBoolean("learn", true)) return
        if (word.length !in 2..24 || !word.all { Suggest.letter(it) }) return
        val last = if (previous.isEmpty()) "" else Suggest.low(board.code, previous)
        Dictionaries.learned(this).add(board.code, last, Suggest.low(board.code, word), times)
    }

    /** A word has just ended: it may be corrected, and is learned. [ending] is what comes after it. */
    private fun finishWord(ending: String) {
        val input = currentInputConnection ?: return
        val board = keys?.typing ?: return
        if (!offers || careful || !Layouts.spaced(board.code)) return
        val before = input.getTextBeforeCursor(64, 0) ?: return
        val typed = Suggest.word(before)
        if (typed.isEmpty()) return
        // a shortcut is meant as typed, not a mistake to correct or a word to learn
        if (Clips.meant(this, before) != null) return
        var word = typed
        if (ending.isNotEmpty() && typed != kept && Models.prefs(this).getBoolean("autocorrect", false)) {
            val lexicon = Dictionaries.lexicon(this, board, ::later)
            Suggest.fix(lexicon, Dictionaries.learned(this), board.code, typed)?.let {
                input.beginBatchEdit()
                input.deleteSurroundingText(typed.length, 0)
                input.commitText(it, 1)
                input.endBatchEdit()
                word = it
                fixed = Triple(typed, it, ending)
            }
        }
        learn(board, Suggest.previous(before), word)
    }

    /** Delete right after a correction brings back what was typed. */
    private fun unfix(undo: Triple<String, String, String>?): Boolean {
        val (typed, word, ending) = undo ?: return false
        val input = currentInputConnection ?: return false
        if (input.getTextBeforeCursor(word.length + ending.length, 0)?.toString() != word + ending) return false
        input.beginBatchEdit()
        input.deleteSurroundingText(word.length + ending.length, 0)
        input.commitText(typed, 1)
        input.endBatchEdit()
        kept = typed
        keys?.typing?.let { learn(it, "", typed, 2) }
        return true
    }

    /** An offered word takes the place of what was being typed. */
    private fun pick(word: String) {
        val input = currentInputConnection ?: return
        val board = keys?.typing ?: return
        val before = input.getTextBeforeCursor(64, 0) ?: return
        val typed = Suggest.word(before)
        shortcut?.let { (cut, clip) ->
            if (word == clip.text) {
                // the shortcut gives way to the whole text, exactly as it was kept
                if (before.toString().endsWith(cut)) {
                    input.beginBatchEdit()
                    input.deleteSurroundingText(cut.length, 0)
                    input.commitText(clip.text, 1)
                    input.endBatchEdit()
                }
                shortcut = null
                autoSpace = false
                lastSpace = 0
                return
            }
        }
        if (word == face) {
            // the word stays as it was typed, and its emoji follows it
            input.commitText(if (typed.isEmpty()) "$word " else " $word ", 1)
            if (!incognito) Emojis.keep(this, word)
            if (typed.isNotEmpty()) learn(board, Suggest.previous(before), typed)
            autoSpace = true
            lastSpace = 0
            return
        }
        input.beginBatchEdit()
        if (typed.isNotEmpty()) input.deleteSurroundingText(typed.length, 0)
        input.commitText("$word ", 1)
        input.endBatchEdit()
        autoSpace = true
        lastSpace = 0
        // keeping one's own spelling says it is meant
        learn(board, Suggest.previous(before), word, if (word == typed) 2 else 1)
    }

    /** The swiped word is still right before the cursor. */
    private fun stands(last: Swiped) =
        currentInputConnection?.getTextBeforeCursor(last.text.length, 0)?.toString() == last.text

    /** What a swipe wrote was neither taken back nor changed: it is learned. */
    private fun accept(last: Swiped) {
        val before = currentInputConnection?.getTextBeforeCursor(64, 0)?.toString() ?: return
        if (before.endsWith(last.text))
            learn(last.board, Suggest.word(before.removeSuffix(last.text).trimEnd(' ')), last.word)
    }

    /** A word was drawn over the letters: the likeliest reading is written, the others are offered. */
    private fun glide(stroke: Stroke) {
        val input = currentInputConnection ?: return
        val board = keys?.typing ?: return
        swiped?.let(::accept)
        swiped = null
        fixed = null
        Clips.used()
        keys?.copied = ""
        val lexicon = Dictionaries.lexicon(this, board, ::later)
        if (lexicon == null) {
            if (!Dictionaries.has(this, board.code)) tell(Tongue.format("Swiping needs the %s dictionary", board.shown()), false, "Download", "keyboard", 4)
            return
        }
        val start = SystemClock.uptimeMillis()
        val like = when (stroke.shift) { 2 -> "AA"; 1 -> "A"; else -> "a" }
        val readings = stroke.words(lexicon, Dictionaries.learned(this), board.code)
            .map { Suggest.shape(board.code, Suggest.contracted(board.code, it), like) }.distinct()
        // counts and timing only, never the words
        Log.i("Dictagram", "swipe: ${readings.size} readings in ${SystemClock.uptimeMillis() - start} ms")
        val word = readings.firstOrNull() ?: return
        // drawn into the emoji search, not into the app
        if (searching) {
            finder?.write(word)
            return
        }
        // a swiped word brings its own space after a word or a sign
        val last = input.getTextBeforeCursor(1, 0)?.firstOrNull()
        val lead = if (!careful && last != null && last != '\'' && last != '’' &&
            (Suggest.letter(last) || last.isDigit() || last in Suggest.SIGNS)) " " else ""
        val text = if (careful) word else "$word "
        input.commitText(lead + text, 1)
        swiped = Swiped(board, word, text, readings)
        autoSpace = !careful
        lastSpace = 0
        later()
    }

    /** Another reading of the same swipe takes the place of the written one. */
    private fun reread(last: Swiped, word: String) {
        val input = currentInputConnection ?: return
        val text = if (careful) word else "$word "
        input.beginBatchEdit()
        input.deleteSurroundingText(last.text.length, 0)
        input.commitText(text, 1)
        input.endBatchEdit()
        swiped = Swiped(last.board, word, text, listOf(word) + (last.readings - word))
        autoSpace = !careful
        later()
    }

    private fun type(text: String, spaced: Boolean) {
        val input = currentInputConnection ?: return
        val language = keys?.typing?.code
        if (text.length == 1 && text[0] in Suggest.SIGNS) {
            finishWord(text)
            if (spaced && input.getTextBeforeCursor(1, 0)?.toString() == " ") input.deleteSurroundingText(1, 0)
        } else if (language == "ko" && text.length == 1) {
            return hangul(input, text[0])
        } else if (language == "vi" && text.length == 1 && !careful && !passwordField()) {
            val word = Suggest.word(input.getTextBeforeCursor(32, 0) ?: "")
            Composer.telex(word, text[0])?.let { return replace(input, word.length, it) }
        }
        input.commitText(text, 1)
    }

    private fun replace(input: InputConnection, length: Int, by: String) {
        input.beginBatchEdit()
        input.deleteSurroundingText(length, 0)
        input.commitText(by, 1)
        input.endBatchEdit()
    }

    /** Korean letters build syllables. Only what was just typed takes the next one, not text already there. */
    private fun hangul(input: InputConnection, letter: Char) {
        val last = input.getTextBeforeCursor(1, 0)?.lastOrNull()
        val joined = if (last != null && last == composed) Composer.hangul(last, letter) else null
        if (joined == null) input.commitText(letter.toString(), 1) else replace(input, 1, joined)
        composed = joined?.last() ?: letter
    }

    /** Delete takes a syllable being typed apart, one letter at a time. */
    private fun unjoin(): Boolean {
        val input = currentInputConnection ?: return false
        val less = if (input.getTextBeforeCursor(1, 0)?.lastOrNull() == composed) Composer.hangulBack(composed) else null
        composed = less?.last() ?: ' '
        if (less == null) return false
        replace(input, 1, less)
        return true
    }

    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        if (panel?.visibility != View.VISIBLE) voice.drop()
        translator.drop()
        if (!visible) {
            Dictionaries.drop()
            Emojis.drop()
        }
    }

    override fun onDestroy() {
        clipboard().removePrimaryClipChangedListener(copies)
        Models.prefs(this).unregisterOnSharedPreferenceChangeListener(changed)
        voice.release()
        translator.release()
        super.onDestroy()
    }

    private fun updateShift() {
        val info = currentInputEditorInfo ?: return
        val caps = info.inputType != InputType.TYPE_NULL && (currentInputConnection?.getCursorCapsMode(info.inputType) ?: 0) != 0
        keys?.autoShift(caps && !searching)
    }

    /** The background and the navigation bar take the keyboard's color. */
    @Suppress("DEPRECATION")
    private fun style() {
        val theme = Theme(this)
        root?.setBackgroundColor(theme.back)
        (root as? Shell)?.edge = when {
            ground?.afloat != true -> 0
            theme.dark -> 0x3DFFFFFF
            else -> 0x29000000
        }
        grip?.ink = theme.text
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

    /** From emoji or the clipboard: a dictation that is running stays up. */
    private fun backToKeys() {
        finder?.visibility = View.GONE
        emoji?.visibility = View.GONE
        clips?.visibility = View.GONE
        keys?.visibility = View.VISIBLE
        rise(keys, 16)
        later()
    }

    private fun showKeys() {
        val away = keys?.visibility != View.VISIBLE
        turn++
        finder?.visibility = View.GONE
        panel?.visibility = View.GONE
        emoji?.visibility = View.GONE
        clips?.visibility = View.GONE
        keys?.visibility = View.VISIBLE
        panel?.keepScreenOn = false
        if (away) rise(keys, 16)
        later()
    }

    /** While emoji are searched the keys write into the search; true when it took the key. */
    private fun searched(act: Act, text: String): Boolean {
        val search = finder ?: return false
        when (act) {
            Act.TEXT -> search.type(text)
            Act.SPACE -> search.type(" ")
            Act.DELETE -> if (!search.erase()) openEmoji()
            Act.ENTER, Act.EMOJI -> openEmoji()
            // the app's text and its cursor stay as they are
            Act.LEFT, Act.RIGHT, Act.UP, Act.DOWN, Act.SELECT_WORDS, Act.DELETE_SELECTED, Act.SUGGEST, Act.NONE -> {}
            // another tool: the search is over, and the key does what it always does
            else -> {
                search.visibility = View.GONE
                return false
            }
        }
        return true
    }

    private fun findEmoji() {
        val keyboard = keys ?: return
        val search = finder ?: return
        emoji?.visibility = View.GONE
        keyboard.visibility = View.VISIBLE
        search.visibility = View.VISIBLE
        search.open(keyboard.typing)
        keyboard.autoShift(false)
        keyboard.suggest(emptyList())
        rise(search, 12)
    }

    private fun key(act: Act, text: String) {
        if (searching && searched(act, text)) return
        val input = currentInputConnection
        val undo = fixed
        fixed = null
        val spaced = autoSpace
        autoSpace = false
        val last = swiped
        swiped = null
        if (act != Act.TEXT && act != Act.DELETE) composed = ' '
        // typing on, or a space or a sign after a swiped word, accepts it
        if (last != null && act != Act.DELETE && act != Act.SUGGEST) accept(last)
        // the offered copy gives way to typing
        if (act == Act.TEXT || act == Act.SPACE || act == Act.ENTER || act == Act.DELETE) {
            Clips.used()
            keys?.copied = ""
        }
        when (act) {
            Act.TEXT -> type(text, spaced)
            Act.SPACE -> if (spaced && input?.getTextBeforeCursor(1, 0)?.toString() == " ") {
                lastSpace = SystemClock.uptimeMillis()
            } else space()
            // right after a swipe the whole word goes at once
            Act.DELETE -> if (last != null && stands(last)) input?.deleteSurroundingText(last.text.length, 0)
                else if (!unjoin() && !unfix(undo)) sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL)
            Act.ENTER -> {
                finishWord("")
                sendKeyChar('\n')
            }
            Act.SUGGEST -> if (last != null && stands(last)) reread(last, text) else pick(text)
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
            // in a password field the key pastes at once, with nothing on show
            Act.PASTE -> if (passwordField() || !Clips.on(this)) paste() else openClips()
            Act.CLIP -> {
                val copy = Clips.offered()
                Clips.used()
                keys?.copied = ""
                if (copy.isNotEmpty()) input?.commitText(copy, 1)
            }
            Act.MIC -> dictate()
            Act.SETTINGS -> settings()
            Act.TRANSLATE -> translateTyped()
            Act.LANGUAGE -> (getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager).showInputMethodPicker()
            else -> {}
        }
    }

    /** A second space right after a word turns the first one into a period. */
    private fun space() {
        finishWord(" ")
        val input = currentInputConnection ?: return
        val now = SystemClock.uptimeMillis()
        val before = input.getTextBeforeCursor(2, 0)
        // the sentence is closed with its own script's mark, where it has one
        val stop = Layouts.stop(keys?.typing?.code ?: "en")
        if (now - lastSpace < 700 && Models.prefs(this).getBoolean("quickPeriod", true) && !passwordField() &&
            stop.isNotEmpty() && before?.length == 2 && (Suggest.letter(before[0]) || before[0].isDigit()) &&
            before[1] == ' ') {
            input.deleteSurroundingText(1, 0)
            input.commitText("$stop ", 1)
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

    /** As high as the keys, in their place. */
    private fun under(view: View) {
        val tall = keys?.height ?: return
        view.layoutParams = (view.layoutParams as LinearLayout.LayoutParams).apply { height = tall }
    }

    private fun openEmoji() {
        val keyboard = keys ?: return
        val faces = emoji ?: return
        finder?.visibility = View.GONE
        under(faces)
        faces.open("ABC")
        keyboard.visibility = View.GONE
        faces.visibility = View.VISIBLE
        rise(faces, 28)
    }

    private fun openClips() {
        val keyboard = keys ?: return
        val history = clips ?: return
        finder?.visibility = View.GONE
        under(history)
        // what was copied while another keyboard was in use is taken now
        if (!incognito) Clips.copied(this, true) { history.refresh() }
        history.open()
        keyboard.visibility = View.GONE
        history.visibility = View.VISIBLE
        rise(history, 28)
    }

    private fun insert(text: String) {
        currentInputConnection?.commitText(text, 1)
        Clips.used()
        backToKeys()
    }

    /** Into the field where it takes pictures, else onto the clipboard for a long-press paste. */
    private fun insertPicture(clip: Clip) {
        val uri = Pics.uri(this, clip.text)
        val mime = Pics.mime(clip.text)
        val field = currentInputConnection
        val takes = currentInputEditorInfo
        if (Build.VERSION.SDK_INT >= 25 && field != null &&
            takes?.contentMimeTypes?.any { ClipDescription.compareMimeTypes(mime, it) } == true
        ) {
            val content = InputContentInfo(uri, ClipDescription("picture", arrayOf(mime)), null)
            if (field.commitContent(content, InputConnection.INPUT_CONTENT_GRANT_READ_URI_PERMISSION, null)) {
                backToKeys()
                return
            }
        }
        (getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager)
            .setPrimaryClip(ClipData.newUri(contentResolver, "picture", uri))
        tell("This field takes no pictures. Copied: long-press to paste.")
        backToKeys()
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

    /** "Send when I finish": the enter key is pressed for the person, never in a password field. */
    private fun pressesEnter(): Boolean {
        if (!Models.prefs(this).getBoolean("sendAfter", false) || passwordField()) return false
        return sendsOnEnter(currentInputEditorInfo?.imeOptions ?: return false)
    }

    private fun passwordField(): Boolean {
        val type = currentInputEditorInfo?.inputType ?: return false
        val kind = type and InputType.TYPE_MASK_CLASS
        val variation = type and InputType.TYPE_MASK_VARIATION
        return (kind == InputType.TYPE_CLASS_TEXT && (variation == InputType.TYPE_TEXT_VARIATION_PASSWORD ||
            variation == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD || variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD)) ||
            (kind == InputType.TYPE_CLASS_NUMBER && variation == InputType.TYPE_NUMBER_VARIATION_PASSWORD)
    }

    /**
     * Says [text] over the keys, with a button to the settings page that puts it right when [fix] names
     * one. A toast only where there are no keys to say it over.
     */
    private fun tell(text: String, bad: Boolean = false, fix: String? = null, page: String? = null, tab: Int = 0,
                     stay: Long = 0) {
        val card = notice
        // one of the app's own sentences is said in its language; one already made from parts passes through
        val words = Tongue.tr(text)
        if (card == null || !isInputViewShown) Toast.makeText(this, words, Toast.LENGTH_LONG).show()
        else card.show(words, bad, fix?.let(Tongue::tr), stay) { settings(page, tab) }
    }

    private fun dictate() {
        // the mic key again ends the dictation
        if (panel?.visibility == View.VISIBLE) return button(2)
        if (passwordField()) return tell("Dictation is off in password fields")
        if (checkCallingOrSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            // no page named before the setup is done: the setup asks for the microphone itself
            val done = Models.prefs(this).getBoolean("wizardDone", false)
            return tell("Dictation needs the microphone", true, "Allow", if (done) "dictation" else null)
        }
        if (!Models.ready(this)) return tell("No speech language is downloaded", true, "Download", "languages")
        panel?.open(targetName())
        panel?.visibility = View.VISIBLE
        panel?.keepScreenOn = true
        lastPreview = 0L
        voice.start(keep = !incognito)
    }

    private fun targetName() = Translation.target(this).let { if (it.isEmpty()) "" else Models.name(it) }

    /** The popup's translate button: off, then each language whose packs are on the phone. */
    private fun nextTarget() {
        val all = listOf("") + Translation.installed(this)
        // the words being spoken are worth more than a trip to the settings
        if (all.size == 1) return tell("No translation is downloaded", false, "Download", "languages", 1)
        Translation.choose(this, all[(all.indexOf(Translation.target(this)) + 1) % all.size])
        panel?.target = targetName()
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
            if (at == turn && out != null && to == Translation.target(this)) panel?.translated = out
        }
    }

    /** The speaking is over: type it, translated if that was asked for. */
    private fun dictated(text: String, language: String, audio: String) {
        val to = Translation.target(this)
        val from = language.ifEmpty { Languages.guess(text) }
        // a password or incognito field leaves no trace, of words or of sound
        val secret = incognito
        fun remember(value: String) {
            if (secret) History.discard(this, audio) else History.add(this, value, from, audio)
        }
        // what could not be translated is never sent by itself: it is not what was meant to go
        fun type(value: String, send: Boolean = true) {
            val press = send && pressesEnter()
            currentInputConnection?.commitText(if (press) value else "$value ", 1)
            remember(value)
            showKeys()
            if (press) sendKeyChar('\n')
        }
        if (text.isBlank()) {
            History.discard(this, audio)
            return showKeys()
        }
        if (to.isEmpty() || to == from) return type(text)
        if (!Translation.ready(this, from, to)) {
            tell(Tongue.format("Typed as spoken: %s translation is not downloaded", Models.name(from)), true, "Download",
                "languages", 1)
            return type(text, send = false)
        }
        panel?.translated = Tongue.tr("Translating\u2026")
        val at = turn
        translator.translate(from, to, text) { out ->
            // the field is gone: the words wait in History
            if (at != turn) return@translate remember(text)
            if (out.isNullOrBlank()) tell("Could not translate, typed as spoken", true)
            type(when {
                out.isNullOrBlank() -> text
                Models.prefs(this).getBoolean("keepOriginal", false) -> "$text\n$out"
                else -> out
            }, send = !out.isNullOrBlank())
        }
    }

    /** The toolbar's translate key: the selected text, or what is before the cursor, is replaced. */
    private fun translateTyped() {
        if (passwordField()) return tell("Translation is off in password fields")
        val input = currentInputConnection ?: return
        val selected = input.getSelectedText(0)?.toString().orEmpty()
        val text = selected.ifEmpty { input.getTextBeforeCursor(2000, 0)?.toString().orEmpty() }
        // an empty field: the key translates what is being read instead
        if (text.isBlank()) return translateScreen()
        val from = Languages.guess(text, Models.prefs(this).getString("speech", "") ?: "")
        val to = Languages.other(from, Translation.target(this))
        if (!Translation.ready(this, from, to)) {
            return tell(Tongue.format("%s to %s is not downloaded", Models.name(from), Models.name(to)), true, "Download",
            "languages", 1)
        }
        tell("Translating\u2026", stay = 30_000)
        val at = turn
        translator.translate(from, to, text.trim()) { out ->
            notice?.hide()
            val now = currentInputConnection
            if (at != turn || now == null) return@translate
            if (out.isNullOrBlank()) return@translate tell("Could not translate", true)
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
            0 -> { voice.cancel(keep = true); showKeys(); settings() }
            1 -> Models.nextLanguage(this).let { voice.language(it); tell(Models.name(it)) }
            2 -> if (voice.message.isEmpty()) voice.finish() else { voice.cancel(); showKeys() }
            3 -> (getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager)
                .setPrimaryClip(ClipData.newPlainText("Dictagram", voice.text()))
            4 -> voice.paused = !voice.paused
            5 -> { voice.cancel(); showKeys() }
            6 -> nextTarget()
        }
    }

    private fun translateScreen() {
        if (!ScreenReader.possible) return tell("Type or select something to translate")
        val reader = ScreenReader.live
            ?: return tell("To translate the screen, turn it on once", false, "Turn on", "translate")
        // the keyboard steps aside first: what it covers is part of the screen
        requestHideSelf(0)
        reader.translate()
    }

    private fun settings(page: String? = null, tab: Int = 0) {
        val open = Intent(this, SettingsActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        // the app may be open already: the page asked for must reach it, not just bring it forward
        open.addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)
        if (page != null) open.putExtra("page", page).putExtra("tab", tab)
        startActivity(open)
    }
}
