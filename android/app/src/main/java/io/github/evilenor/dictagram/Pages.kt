package io.github.evilenor.dictagram

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.view.Gravity
import android.view.View
import android.view.inputmethod.InputMethodManager
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.Toast

internal fun SettingsActivity.prefs() = Models.prefs(this)

internal fun SettingsActivity.toast(text: String) = Toast.makeText(this, Tongue.tr(text), Toast.LENGTH_SHORT).show()

// ---- Dictation ----

internal fun SettingsActivity.dictationPage(page: LinearLayout) {
    ui.add(page, Hero(this) {
        if (Models.ready(this)) "Tap the mic on the keyboard and speak" else "A few steps, then just speak"
    }, 2)
    setupCard(page)
    ui.tabs(page, listOf("Voice", "Text", "Panel"), tab) { openTab(it) }
    when (tab) {
        1 -> textTab(page)
        2 -> panelTab(page)
        else -> voiceTab(page)
    }
    tryField(page)
}

internal class Step(val title: String, val hint: String, val done: () -> Boolean, val act: () -> Unit)

internal fun SettingsActivity.steps(): List<Step> {
    val input = getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager
    return listOf(
        Step("Turn on the keyboard", "In Android's keyboard list",
            { input.enabledInputMethodList.any { it.packageName == packageName } }) {
            startActivity(Intent(Settings.ACTION_INPUT_METHOD_SETTINGS))
        },
        Step("Switch to Dictagram", "Choose it as the current keyboard", {
            try {
                Settings.Secure.getString(contentResolver, Settings.Secure.DEFAULT_INPUT_METHOD)
                    ?.startsWith("$packageName/") == true
            } catch (e: SecurityException) {
                false
            }
        }) { input.showInputMethodPicker() },
        Step("Allow the microphone", "Used only while you dictate", {
            Build.VERSION.SDK_INT < 23 ||
                checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
        }) {
            if (Build.VERSION.SDK_INT >= 23) requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), 1)
        },
        Step("Download a language", "Once, about 30\u201340 MB", { Models.ready(this) }) { go("languages") },
    )
}

/** Shown until every step is done. */
private fun SettingsActivity.setupCard(page: LinearLayout) {
    val steps = steps()
    val state = steps.map { it.done() }
    live.add { if (steps.map { it.done() } != state) redraw() }
    if (state.all { it }) return
    ui.title(page, Tongue.format("Finish setup \u00b7 %d of 4 done", state.count { it }))
    val next = state.indexOf(false)
    steps.forEachIndexed { i, step -> stepCard(page, i, step, state[i], i == next, small = true) }
}

private fun SettingsActivity.voiceTab(page: LinearLayout) {
    val spoken = listOf("" to "Auto-Detect") + Models.installed(this).map { it to Models.name(it) }
    val card = ui.card(page, "globe", "Spoken language", "Auto-Detect picks it sentence by sentence")
    ui.chips(card.body, spoken, { prefs().getString("speech", "") ?: "" }, listOf("Get languages" to { go("languages") })) {
        prefs().edit().putString("speech", it).apply()
    }
    ui.option(page, "words", "Mixed speech", "Fill gaps with your other language", "mixed", true)
    ui.title(page, "While you speak")
    ui.pick(page, "clock", "Stop after silence", "Ends the dictation by itself", "silence", "0",
        listOf("0" to "Off", "2" to "2 s", "4" to "4 s", "8" to "8 s"))
    ui.option(page, "sound", "Sounds", "A soft tick when listening starts and ends", "sounds", true)
    ui.option(page, "mute", "Pause other sound", "Music and videos wait while you speak", "muteOthers", true)
    ui.title(page, "Speed and memory")
    ui.pick(page, "memory", "Free memory when unused", "Models kept in memory start the next dictation sooner",
        "unload", "120", listOf("30" to "30 s", "120" to "2 min", "300" to "5 min"))
    ui.pick(page, "go", "Speed", "Automatic times your dictations and picks for this phone. Fastest shows words a phrase at a time, Most careful reads twice",
        "speed", "auto", listOf("auto" to "Automatic", "fast" to "Fastest", "careful" to "Most careful"))
}

private fun SettingsActivity.textTab(page: LinearLayout) {
    ui.option(page, "text", "Divide into paragraphs", "Long text is easier to read", "paragraphs", true)
    ui.option(page, "text", "Drop the last full stop", "For chat messages and search boxes", "noPeriod", false)
    ui.option(page, "text", "Numbers as 0-9", "Instead of Persian or Arabic digits", "latinDigits", false)
    ui.option(page, "go", "Send when I finish", "Presses enter for you, only where enter sends or searches", "sendAfter", false)
    commandRows(page)
    val card = ui.card(page, "words", "My words", "One a line: a name to favour, or  heard = written. Saved as you type.")
    val field = ui.field("Evilenor\n\u06af\u06cc\u062a \u0647\u0627\u0628 = GitHub").apply {
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or
            InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        minLines = 4
        gravity = Gravity.TOP
        textDirection = View.TEXT_DIRECTION_FIRST_STRONG
        // sunk into its card, not another card on top of it
        background = ui.shape(Palette.WINDOW, 14, Palette.EDGE)
        setText(Words.read(context))
    }
    field.addTextChangedListener(object : TextWatcher {
        override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
        override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
        override fun afterTextChanged(s: Editable?) {
            Words.write(field.context, s.toString())
        }
    })
    ui.add(card.body, field, 10)
}

private fun SettingsActivity.commandRows(page: LinearLayout) {
    ui.title(page, "Voice commands")
    ui.option(page, "words", "Spoken punctuation", "Say marks and edits, in your own languages", "voiceCommands", true) { redraw() }
    if (!Commands.on(this)) return
    ui.option(page, "go", "Show it as you speak", "Commands happen while you talk", "liveCommands", true)
    val inside = ui.fold(page, "text", "What you can say", "The words for every mark and edit, in your languages")
    val mine = (Commands.mine(this) + "en").distinct()
    val shown = prefs().getString("sayIn", null)?.takeIf { it in mine } ?: mine.first()
    if (mine.size > 1) ui.chips(inside, mine.map { it to Models.name(it) }, { shown }, key = "sayIn") {
        prefs().edit().putString("sayIn", it).apply()
        redraw()
    }
    for (line in Native.commandList(shown).split('\n')) {
        val (gives, english, own) = line.split('\t').takeIf { it.size == 3 } ?: continue
        val row = ui.line()
        row.addView(ui.label(gives, 18f, Palette.LINK, true).apply { gravity = Gravity.CENTER }, LinearLayout.LayoutParams(ui.dp(40), -2))
        val say = own.ifEmpty { english }.replace("/", "  ·  ")
        row.addView(ui.label(say, 14f).apply {
            textDirection = View.TEXT_DIRECTION_FIRST_STRONG
            textAlignment = View.TEXT_ALIGNMENT_VIEW_START
        }, LinearLayout.LayoutParams(0, -2, 1f))
        ui.add(inside, row, 8)
    }
}

// ---- Translate ----

internal fun SettingsActivity.translatePage(page: LinearLayout) {
    targetCard(page, true)
    screenCard(page)
    ui.title(page, "When you dictate")
    ui.option(page, "text", "Type the original too", "The words as spoken, then the translation", "keepOriginal", false)
    ui.option(page, "clock", "Translate while I speak", "Small phones translate when you finish", "livePreview", true)
    sounds(page)
    ui.note(page, "The translate key on the keyboard also translates what you typed or selected.")
    tryField(page)
}

/** Reading any app in your own language: what it does, turning it on, and the language to read in. */
private fun SettingsActivity.screenCard(page: LinearLayout) {
    if (!ScreenReader.possible) return
    ui.title(page, "Translate the screen")
    val on = ScreenReader.enabled(this)
    val card = ui.card(page, "translate", if (on) "On" else "Read any app in your language",
        "In a chat or a post, tap the translate key while the field is empty")
    if (on) {
        val here = Translation.installed(this)
        if (here.size > 1) {
            ui.chips(card.body, here.map { it to Models.name(it) }, { Translation.screenTarget(this) }) {
                prefs().edit().putString("screenTo", it).apply()
            }
        } else ui.actions(card.body, listOf("Download languages" to { go("languages", 1) }))
        return
    }
    ui.actions(card.body, listOf("Turn on" to {
        confirm("Dictagram reads the words on the screen only at the moment you ask, translates them on this " +
            "phone, and keeps and sends nothing. Turn on Dictagram in Accessibility.", "Open") {
            startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
        }
    }, "App info" to {
        startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$packageName")))
    }))
    if (Build.VERSION.SDK_INT >= 33) ui.note(page,
        "If Android says the setting is restricted: open App info, tap the menu at the top and allow restricted settings.")
}

/** The translator's own choices: who speaks, to whom, how politely, and which written form. */
private fun SettingsActivity.sounds(page: LinearLayout) {
    ui.title(page, "How it sounds")
    ui.note(page, "For dictation, typed text and files. A language with no such difference ignores the choice.")
    ui.pick(page, "mic", "I am", "", "trSpeaker", "", listOf("" to "Not said", "m" to "A man", "f" to "A woman"))
    ui.pick(page, "globe", "I am speaking to", "", "trListener", "",
        listOf("" to "Not said", "m" to "A man", "f" to "A woman", "many" to "Several people"))
    ui.pick(page, "words", "Tone", "", "trTone", "",
        listOf("" to "As it comes", "formal" to "Formal", "informal" to "Casual"))
    val target = Translation.target(this)
    // the forms of the language translated into; of every one on the phone when none is set
    val languages = if (target.isNotEmpty()) listOf(target) else Translation.installed(this)
    for (language in languages) {
        val forms = Languages.FORMS[language] ?: continue
        ui.pick(page, "text", Tongue.format("%s as written in", Models.name(language)), "", "trForm.$language", "0",
            forms.mapIndexed { i, form -> "$i" to form })
    }
    ui.pick(page, "go", "Quality", "Best weighs more readings of each sentence and takes longer", "trQuality", "auto",
        listOf("auto" to "Automatic", "fast" to "Fast", "best" to "Best"))
}

internal fun megabytes(bytes: Long) = Tongue.format("%d MB", (bytes + 999_999) / 1_000_000)

/** The language dictation and typed text are translated into, and what that still needs. */
internal fun SettingsActivity.targetCard(page: LinearLayout, more: Boolean) {
    val target = Translation.target(this)
    val known = (Translation.installed(this) + target).filter { it.isNotEmpty() }.distinct()
        .ifEmpty { Translation.suggested(this) }
    val card = ui.card(page, "globe", "Translate into", "Done on this phone; nothing is sent")
    ui.chips(card.body, listOf("" to "Off") + known.map { it to Models.name(it) }, { Translation.target(this) }) {
        Translation.choose(this, it)
        redraw()
    }
    if (more) ui.actions(card.body, listOf("More languages" to { go("languages", 1) }))
    if (target.isNotEmpty()) packStatus(page, target)
}

/** "Persian \u21c4 English": whether both sides are on the phone, and getting them. [pair] ends with [target]. */
internal fun SettingsActivity.packStatus(page: LinearLayout, target: String,
    pair: List<String> = Translation.pair(this, target)) {
    val from = pair.dropLast(1).joinToString(", ") { Models.name(it) }
    val card = ui.card(page, "download", "$from  \u21c4  ${Models.name(target)}", " ")
    val bar = Bar(this)
    ui.add(card.body, bar, 8)
    var paint: () -> Unit = {}
    val get = ui.chip("Download") {
        Translation.download(this, pair.filter { !Translation.has(this, it) })
        paint() // at once: a retry that fails straight away is still seen to have tried
    }
    // hidden as a whole line, so that a ready card keeps no room for a button that is not there
    val action = ui.line().apply { addView(get) }
    ui.add(card.body, action, 8)
    var last = ""
    paint = {
        // one language downloads at a time, in the order of the pair
        val busy = pair.firstOrNull { (Translation.progress[it] ?: -1) >= 0 }
        val percent = busy?.let { Translation.progress[it] } ?: 0
        val failed = if (busy != null) null else pair.firstOrNull { Translation.progress[it] == Translation.FAILED }
        val lacking = if (busy != null) emptyList() else Translation.lacking(this, pair)
        // named, so that it is plain whose packs the download is for
        val missing = if (busy != null) emptyList() else Translation.missing(this, pair)
        val whose = listed(missing.map { Models.name(it) })
        val line = when {
            busy != null -> Tongue.format("Downloading %s  \u00b7  %d%%", Models.name(busy), percent)
            failed != null -> Stopped.why("translate:$failed")
            lacking.isEmpty() -> Tongue.tr("Ready. Translates both ways, without the internet.")
            else -> {
                val size = megabytes(lacking.sumOf { it.size })
                val first = if (whose.isEmpty()) Tongue.format("%s to download", size)
                else Tongue.format("%s to download for %s", size, whose)
                if (Translation.hasEngine(this)) first else first + ". " + Tongue.format(
                    "%s of it is the translator, which every language shares.", megabytes(Translation.engineSize))
            }
        }
        // only when it changed: the same text again would redraw the page twice a second
        if (line != last) {
            last = line
            card.hint.text = line
            bar.percent = percent
            bar.visibility = if (busy != null) View.VISIBLE else View.GONE
            get.text = Tongue.tr(if (failed != null) "Retry" else "Download")
            get.visibility = if (busy == null && lacking.isNotEmpty()) View.VISIBLE else View.GONE
            action.visibility = get.visibility
        }
    }
    live.add(paint)
}

private fun SettingsActivity.panelTab(page: LinearLayout) {
    ui.add(page, PanelView(this, null) {}, 10)
    ui.pick(page, "words", "What the panel shows", "", "panelShows", "live",
        listOf("live" to "Your words", "voice" to "Voice only")) { redraw() }
    ui.pick(page, "expand", "Panel size", "How big the dictation panel appears", "panelSize", "normal",
        listOf("small" to "Compact", "normal" to "Normal", "large" to "Large")) { redraw() }
}

// ---- Keyboard ----

internal fun SettingsActivity.keyboardPage(page: LinearLayout) {
    ui.tabs(page, listOf("Languages", "Layout", "Feel", "Look", "Words"), tab) { openTab(it) }
    when (tab) {
        1 -> {
            ui.option(page, "numbers", "Number row", "Digits always above the letters", "numbers", false)
            ui.option(page, "signs", "Signs on the keys", "The small sign a long press types", "keyHints", true)
            ui.option(page, "arrows", "Arrow keys", "A row under the space bar to move the cursor", "arrows", true)
            ui.pick(page, "height", "Key height", "", "keyHeight", "normal",
                listOf("small" to "Small", "normal" to "Normal", "tall" to "Tall"))
            ui.pick(page, "onehand", "One-handed", "The keys move to one side, within your thumb's reach", "oneHand", "off",
                listOf("off" to "Off", "left" to "Left", "right" to "Right"))
            ui.option(page, "float", "Floating keyboard",
                "A smaller keyboard you drag by the handle under it. Holding the one-handed button floats it too",
                "floating", false)
        }
        2 -> {
            ui.option(page, "popup", "Key pop-ups", "The letter shows above your finger", "popups", true)
            ui.option(page, "vibrate", "Vibrate on key press", "", "haptics", true)
            ui.pick(page, "vibrate", "Vibration", "", "vibration", "phone",
                listOf("phone" to "As phone", "light" to "Light", "medium" to "Medium", "strong" to "Strong"))
            ui.option(page, "sound", "Key sound", "", "sound", false)
            ui.pick(page, "sound", "Key sound volume", "", "keyVolume", "medium",
                listOf("quiet" to "Quiet", "medium" to "Medium", "loud" to "Loud"))
            ui.option(page, "shift", "Capital letters by themselves", "At the start of a sentence", "autoCaps", true)
            ui.option(page, "space", "Double space types a period", "", "quickPeriod", true)
            ui.pick(page, "clock", "Long press", "How long to hold a key for its other letters", "longPress", "450",
                listOf("250" to "Short", "450" to "Normal", "650" to "Long"))
        }
        3 -> {
            ui.pick(page, "palette", "Theme", "", "theme", "dark",
                listOf("dark" to "Dictagram", "light" to "Light", "phone" to "As phone"))
            ui.option(page, "palette", "Animations", "Off also when the phone's animations are off", "animations", true)
        }
        4 -> wordsTab(page)
        else -> boardsTab(page)
    }
    tryField(page)
}

private fun SettingsActivity.wordsTab(page: LinearLayout) {
    ui.option(page, "swipe", "Swipe to type", "Draw a word through its letters; it uses that language's dictionary", "swipe", true)
    ui.option(page, "text", "Suggest words", "Above the keys while you type", "suggestions", true)
    ui.option(page, "emoji", "Offer emoji for words", "Type “pizza” and 🍕 stands beside the words; comes with a language's word list", "emojiOffer", true)
    ui.option(page, "text", "Fix typos on space", "Delete right after brings your own word back", "autocorrect", false)
    ui.option(page, "words", "Learn my words", "Never from password or private fields", "learn", true)
    ui.title(page, "Clipboard")
    ui.option(page, "clipboard", "Clipboard history", "Text you copy, kept on this phone to paste again", "clipboard", true) {
        if (!Clips.on(this)) Clips.clear(this, true)
    }
    ui.pick(page, "clock", "Keep unpinned copies", "Pinned ones stay until you remove them", "clipKeep", "1",
        listOf("1" to "1 hour", "24" to "1 day", "0" to "Until deleted"))
    ui.card(page, "pin", "Pinned texts and shortcuts", "Keep a text by hand, give it a shortcut, set the order",
        click = { go("pins") })
    ui.actions(ui.card(page, "trash", "Clear the clipboard history", "Pinned copies too").body, listOf("Clear it" to {
        Clips.clear(this, true)
        toast("Clipboard history cleared")
    }))
    ui.title(page, "Word lists")
    for (board in Layouts.chosen(prefs().getString("boards", "en,fa") ?: "en,fa")) wordList(page, board)
    val own = ui.card(page, "shield", "Learned words", "What you typed stays in this app")
    ui.actions(own.body, listOf("Forget them" to {
        Dictionaries.forget(this)
        toast("Learned words forgotten")
    }))
    ui.note(page, "Word lists: FrequencyWords (CC BY-SA 4.0). Emoji names: Unicode CLDR.")
}

/** One language's word list: getting it, or taking it off the phone. */
private fun SettingsActivity.wordList(page: LinearLayout, board: Board) {
    val source = Dictionaries.all[board.code] ?: run {
        ui.card(page, "words", board.shown(),
            if (Layouts.spaced(board.code)) "No word list is published for it: the words you type are offered"
            else "Written without spaces between words: nothing is suggested")
        return
    }
    val card = ui.card(page, "download", board.shown(), " ")
    val bar = Bar(this)
    ui.add(card.body, bar, 8)
    var paint: () -> Unit = {}
    val button = ui.chip("Download") {
        if (Dictionaries.has(this, board.code)) Dictionaries.delete(this, board.code)
        else Dictionaries.download(this, board.code)
        paint()
    }
    // a list fetched before the keyboard knew emoji has none of their names: they are a small download of their own
    val names = Emojis.source(this, board.code)
    val faces = ui.chip("") {
        Emojis.fetch(this, board.code)
        paint()
    }.apply { visibility = View.GONE }
    val buttons = Flow(this, (8 * resources.displayMetrics.density).toInt())
    buttons.addView(button)
    buttons.addView(faces)
    ui.add(card.body, buttons, 8)
    var last = ""
    paint = {
        val percent = Dictionaries.progress[board.code] ?: -2
        val have = Dictionaries.has(this, board.code)
        // null when there is nothing to offer: no list yet, none published, or the names are already here
        val wanting = if (names == null || !have || Emojis.has(this, board.code)) null
        else Emojis.progress[board.code] ?: -2
        val offer = when {
            names == null || wanting == null -> ""
            wanting >= 0 -> Tongue.format("Emoji names %d%%", wanting)
            wanting == -1 -> Tongue.tr("Retry emoji names")
            else -> Tongue.format("Emoji names \u00b7 %d KB", names.size / 1000)
        }
        if (faces.text.toString() != offer) {
            faces.text = offer
            faces.visibility = if (offer.isEmpty()) View.GONE else View.VISIBLE
        }
        val hint = when {
            percent >= 0 -> Tongue.format("Downloading %d%%", percent)
            have && wanting == -1 -> Tongue.format("Ready. Emoji names: %s", Stopped.why("emoji:${board.code}"))
            have -> Tongue.tr("Ready")
            percent == -1 -> Stopped.why("dictionary:${board.code}")
            else -> Tongue.format("%d KB to download", source.size / 1000)
        }
        if (hint != last) {
            last = hint
            card.hint.text = hint
            bar.percent = percent.coerceAtLeast(0)
            bar.visibility = if (percent >= 0) View.VISIBLE else View.GONE
            button.text = Tongue.tr(if (have) "Delete" else if (percent == -1) "Retry" else "Download")
            button.visibility = if (percent >= 0) View.GONE else View.VISIBLE
        }
    }
    live.add(paint)
}

private fun SettingsActivity.boardsTab(page: LinearLayout) {
    ui.note(page, "Swipe the space bar, or tap the globe, to change language.")
    val chosen = Layouts.chosen(prefs().getString("boards", "en,fa") ?: "en,fa").map { it.code }.toMutableSet()
    val list = ui.column()
    val none = ui.column()
    /** each language, its row and the heading of its part of the list */
    val rows = ArrayList<Triple<Board, View, View>>()
    ui.search(page, "Search languages") { typed ->
        val wanted = typed.trim()
        val headings = HashSet<View>()
        for ((board, row, heading) in rows) {
            val found = wanted.isEmpty() || board.english.contains(wanted, true) || board.shown().contains(wanted, true) ||
                board.name.contains(wanted, true) || board.code.equals(wanted, true)
            row.visibility = if (found) View.VISIBLE else View.GONE
            if (found) headings.add(heading)
        }
        for ((_, _, heading) in rows) heading.visibility = if (heading in headings) View.VISIBLE else View.GONE
        none.visibility = if (headings.isEmpty()) View.VISIBLE else View.GONE
    }
    ui.add(page, list)
    ui.note(none, "No keyboard language has that name. Chinese and Japanese cannot be typed yet.")
    none.visibility = View.GONE
    ui.add(page, none)
    // the chosen ones are on top, to be seen and taken off without looking for them
    val (on, off) = Layouts.boards.partition { it.code in chosen }
    for ((title, part) in listOf("On the keyboard" to on, "More languages" to off)) {
        if (part.isEmpty()) continue
        ui.title(list, title)
        val heading = list.getChildAt(list.childCount - 1)
        for (board in part) {
            val shown = board.shown()
            val row = ui.switch(list, null, board.name, if (shown == board.name) "" else shown,
                board.code in chosen) { keep ->
                if (keep) chosen.add(board.code)
                else if (chosen.size > 1) chosen.remove(board.code)
                else {
                    toast("Keep at least one language")
                    return@switch redraw()
                }
                val codes = Layouts.boards.filter { it.code in chosen }.joinToString(",") { it.code }
                prefs().edit().putString("boards", codes).apply()
            }
            rows.add(Triple(board, row.root, heading))
        }
    }
}
