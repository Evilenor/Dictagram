package io.github.evilenor.dictagram

import android.Manifest
import android.app.AlertDialog
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.drawable.InsetDrawable
import android.os.Build
import android.view.View
import android.widget.LinearLayout
import java.io.File

internal fun SettingsActivity.confirm(question: String, yes: String, act: () -> Unit) {
    AlertDialog.Builder(this).setMessage(question)
        .setPositiveButton(yes) { _, _ -> act() }
        .setNegativeButton("Cancel", null)
        .create()
        .showDressed(ui)
}

/** A window of the app's own: its card color and corners, not the system's grey box. */
internal fun AlertDialog.showDressed(ui: Ui) {
    window?.setBackgroundDrawable(InsetDrawable(ui.shape(Palette.CARD, 24, Palette.EDGE), ui.dp(16)))
    show()
    // the buttons exist only once it is up
    for (which in intArrayOf(AlertDialog.BUTTON_POSITIVE, AlertDialog.BUTTON_NEGATIVE)) {
        getButton(which)?.apply {
            isAllCaps = false
            setTextColor(Palette.LINK)
        }
    }
}

internal fun SettingsActivity.copy(text: String) {
    (getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager)
        .setPrimaryClip(ClipData.newPlainText("Dictagram", text))
    toast("Copied")
}

/** Android's own file window, to read or to save. */
internal fun SettingsActivity.ask(intent: Intent, request: Int) {
    try {
        startActivityForResult(intent.addCategory(Intent.CATEGORY_OPENABLE), request)
    } catch (e: ActivityNotFoundException) {
        toast("This phone has no file window")
    }
}

// ---- Transcribe ----

private fun SettingsActivity.chooseFile() = ask(
    Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*")
        .putExtra(Intent.EXTRA_MIME_TYPES, arrayOf("audio/*", "video/*", "application/ogg")),
    SettingsActivity.PICK_FILE)

private fun SettingsActivity.save(format: String) {
    Transcriber.saving = format
    // a translation is saved beside the original's name, as players expect it: film.fa.srt
    val name = Transcriber.name.substringBeforeLast('.') +
        if (Transcriber.isTranslated(this)) ".${Transcriber.toldInto}" else ""
    val kind = if (format == "txt") "text/plain" else "application/octet-stream"
    ask(Intent(Intent.ACTION_CREATE_DOCUMENT).setType(kind).putExtra(Intent.EXTRA_TITLE, "$name.$format"),
        SettingsActivity.SAVE_FILE)
}

private fun SettingsActivity.begin() {
    if (!Models.ready(this)) {
        toast("Download a language first")
        return go("languages")
    }
    // only so that the progress can be seen in the shade; the work goes on either way
    if (Build.VERSION.SDK_INT >= 33 &&
        checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
        requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 2)
    }
    Transcriber.start(this)
    redraw()
}

internal fun SettingsActivity.transcribePage(page: LinearLayout) {
    val state = Transcriber.state
    if (state == Transcriber.IDLE) {
        val card = ui.card(page, "file", "A recording or a video",
            "Turned into text and subtitles on this phone. You can also share a file to Dictagram from another app.")
        ui.actions(card.body, listOf("Choose a file" to { chooseFile() }))
    } else {
        val card = ui.card(page, "file", Transcriber.name, " ")
        val bar = Bar(this)
        ui.add(card.body, bar, 10)
        bar.visibility = if (state == Transcriber.WORKING) View.VISIBLE else View.GONE
        val text = ui.label("", 14f).apply {
            maxLines = 14
            textDirection = View.TEXT_DIRECTION_FIRST_STRONG
        }
        ui.add(card.body, text, 10)
        when (state) {
            Transcriber.READY -> ui.actions(card.body, listOf(
                "Start" to { begin() },
                "Another file" to { chooseFile() },
                "Clear" to { Transcriber.clear(this); redraw() },
            ))
            Transcriber.WORKING -> ui.actions(card.body, listOf("Stop" to { Transcriber.stop() }))
            Transcriber.FAILED -> ui.actions(card.body, listOf(
                "Try again" to { begin() },
                "Another file" to { chooseFile() },
            ))
            else -> {
                ui.actions(card.body, listOf(
                    "Copy text" to { copy(Transcriber.render(this, "txt")) },
                    "Share" to {
                        val send = Intent(Intent.ACTION_SEND).setType("text/plain")
                            .putExtra(Intent.EXTRA_TEXT, Transcriber.render(this, "txt").take(100_000))
                        startActivity(Intent.createChooser(send, "Share the text"))
                    },
                    "Another file" to { chooseFile() },
                    // the words stay on the phone until this, or another file
                    "Clear" to {
                        confirm("Remove this transcript from the phone?", "Remove") {
                            Transcriber.clear(this)
                            redraw()
                        }
                    },
                ))
                ui.title(card.body, "Save as")
                ui.actions(card.body, listOf(
                    "SRT" to { save("srt") },
                    "VTT" to { save("vtt") },
                    "Text" to { save("txt") },
                    "Lyrics LRC" to { save("lrc") },
                    "JSON" to { save("json") },
                ))
            }
        }
        var shown = -1
        live.add {
            if (Transcriber.state != state) redraw()
            else {
                bar.percent = Transcriber.percent
                val line = when (state) {
                    Transcriber.READY -> Transcriber.note.ifEmpty { "Ready to start" }
                    Transcriber.WORKING -> "${Transcriber.percent}%  \u00b7  ${Transcriber.note}"
                    Transcriber.DONE -> Transcriber.note.ifEmpty { "Done" }
                    else -> Transcriber.note
                }
                // only when it changed: the same text again would redraw the page twice a second
                if (card.hint.text.toString() != line) card.hint.text = line
                val words = Transcriber.words
                if (words.length != shown) {
                    shown = words.length
                    val all = if (words.isEmpty()) "" else Transcriber.preview(this)
                    // while it works the newest words are the ones worth seeing
                    text.text = if (state == Transcriber.WORKING) all.takeLast(600) else all.take(1500)
                    text.visibility = if (all.isEmpty()) View.GONE else View.VISIBLE
                }
            }
        }
    }
    if (state == Transcriber.DONE) {
        retellCard(page)
        subtitleLines(page)
    }
    if (state != Transcriber.WORKING) {
        ui.title(page, "Options")
        val spoken = listOf("" to "Auto-Detect") + Models.installed(this).map { it to Models.name(it) }
        val language = ui.card(page, "globe", "Spoken language", "Auto-Detect switches as the speaker does")
        ui.chips(language.body, spoken, { prefs().getString("fileLanguage", "") ?: "" }) {
            prefs().edit().putString("fileLanguage", it).apply()
        }
        ui.pick(page, "text", "Subtitles", "Standard for films, short for reels, or word by word", "subStyle",
            "standard", listOf("standard" to "Standard", "short" to "Short", "words" to "Word by word")) { redraw() }
        ui.note(page, "My words, paragraphs and Mixed speech from Dictation apply to files too.")
    }
}

/** Translating the finished file: into which language, getting what it needs, and how far it is. */
private fun SettingsActivity.retellCard(page: LinearLayout) {
    val into = Transcriber.into(this)
    val shown = Transcriber.isTranslated(this)
    val busy = Transcriber.translating
    val card = ui.card(page, "globe", "Translate", when {
        busy -> "Starting"
        Transcriber.trouble.isNotEmpty() -> Transcriber.trouble
        shown -> "In ${Models.name(into)}. Copy, Share and Save use it."
        else -> "The subtitles in another language, made on this phone"
    })
    if (busy) {
        val bar = Bar(this)
        ui.add(card.body, bar, 10)
        ui.actions(card.body, listOf("Stop" to { Transcriber.stop() }))
        var last = -1
        live.add {
            if (!Transcriber.translating) redraw()
            else if (Transcriber.translated != last) {
                last = Transcriber.translated
                bar.percent = last
                card.hint.text = "$last% into ${Models.name(into)}. You can leave the app; it goes on."
            }
        }
        return
    }
    val installed = Translation.installed(this)
    if (installed.isEmpty()) {
        ui.actions(card.body, listOf("Get translation languages" to { go("languages", 1) }))
        return
    }
    // a file in one language is not offered a translation into that same language
    val heard = Transcriber.spokenBesides(this, "")
    val others = installed.filter { it == into || heard != listOf(it) }
    ui.chips(card.body, listOf("" to "Original") + others.map { it to Models.name(it) }, { Transcriber.into(this) },
        listOf("More" to { go("languages", 1) })) {
        prefs().edit().putString("fileInto", it).apply()
        redraw()
    }
    if (into.isEmpty()) return
    val spoken = if (shown) emptyList() else Transcriber.spokenBesides(this, into)
    val ready = spoken.all { Translation.ready(this, it, into) }
    if (!shown && ready && spoken.isNotEmpty()) {
        ui.actions(card.body, listOf("Translate into ${Models.name(into)}" to {
            Transcriber.translate(this)
            redraw()
        }))
    }
    if (!shown && spoken.isEmpty()) ui.note(page, "This file is already in ${Models.name(into)}.")
    if (!ready) {
        packStatus(page, into, spoken + into)
        live.add { if (spoken.all { Translation.ready(this, it, into) }) redraw() }
    }
    ui.option(page, "text", "Keep the original line", "What was said, with the translation under it", "fileBoth", false)
    ui.link(page, "Tone, speaker and regional form") { go("dictation", 2) }
}

// ---- Languages ----

internal fun SettingsActivity.languagesPage(page: LinearLayout) {
    ui.tabs(page, listOf("Speech", "Translation", "Storage"), tab) { openTab(it) }
    when (tab) {
        1 -> translationPacks(page)
        2 -> storage(page)
        else -> speechPacks(page)
    }
}

private fun SettingsActivity.speechPacks(page: LinearLayout) {
    val list = ui.column()
    val rows = ArrayList<() -> Unit>()
    fun fill(query: String) {
        list.removeAllViews()
        rows.clear()
        val found = Models.languagePacks.filter { Models.label(it).contains(query.trim(), ignoreCase = true) }
        val (here, away) = found.partition { Models.has(this, it) }
        fun row(pack: Pack) {
            val chip = ui.chip("") {}
            val card = ui.card(list, null, Models.label(pack), " ", chip)
            val bar = Bar(this)
            ui.add(card.body, bar, 8)
            chip.setOnClickListener {
                if (Models.has(this, pack)) {
                    confirm("Delete ${Models.label(pack)}?", "Delete") {
                        Models.delete(this, pack)
                        redraw()
                    }
                } else {
                    Models.download(this, pack)
                    rows.forEach { it() }
                }
            }
            var last = -100
            rows.add {
                val percent = Models.progress[pack.name]
                val has = percent == null && Models.has(this, pack)
                val now = percent ?: if (has) -2 else -3
                if (now != last) {
                    last = now
                    val size = "${pack.size / 1_000_000} MB"
                    val about = Models.note(pack).let { if (it.isEmpty()) "" else "$it  \u00b7  " }
                    val stopped = if (percent == null && !has) Models.paused(this, pack) else null
                    card.hint.text = when {
                        has -> "${about}Downloaded  \u00b7  $size"
                        percent == null -> about + if (stopped == null) size else "Paused at $stopped%  \u00b7  $size"
                        percent < 0 -> Stopped.why("model:${pack.name}")
                        else -> "Downloading  \u00b7  $percent% of $size"
                    }
                    bar.percent = percent ?: 0
                    bar.visibility = if (percent != null && percent >= 0) View.VISIBLE else View.GONE
                    chip.text = when {
                        has -> "Delete"
                        percent == null -> if (stopped == null) "Download" else "Resume"
                        percent < 0 -> "Retry"
                        else -> "$percent%"
                    }
                    ui.paint(chip, !has && percent == null)
                }
            }
        }
        if (here.isNotEmpty()) {
            ui.title(list, "Downloaded")
            here.forEach { row(it) }
        }
        if (away.isNotEmpty()) {
            ui.title(list, "All languages")
            away.forEach { row(it) }
        }
        if (found.isEmpty()) ui.note(list, "No language by that name")
        rows.forEach { it() }
    }
    ui.search(page, "Type to search languages") { fill(it) }
    ui.add(page, list)
    fill("")
    live.add { rows.forEach { it() } }
}

private fun SettingsActivity.translationPacks(page: LinearLayout) {
    // the target and its state, filled again when a download ends, without losing the search below
    val head = ui.column()
    fun fillHead() {
        head.removeAllViews()
        val before = live.size
        targetCard(head, false)
        // filled at once, not at the next tick: its Download button would show for half a second
        live.drop(before).forEach { it() }
    }
    ui.add(page, head)
    fillHead()
    ui.note(page, "One download per language, and it translates both ways. You need two: yours and the " +
        "other one. The first also brings the translator (${megabytes(Translation.engineSize)}).")
    val list = ui.column()
    val rows = ArrayList<() -> Unit>()
    fun fill(query: String) {
        list.removeAllViews()
        rows.clear()
        val found = Translation.languages.filter { Translation.label(it).contains(query.trim(), ignoreCase = true) }
        val (here, away) = found.partition { Translation.has(this, it) }
        fun row(code: String) {
            val chip = ui.chip("") {}
            val card = ui.card(list, null, Translation.label(code), " ", chip)
            val bar = Bar(this)
            ui.add(card.body, bar, 8)
            chip.setOnClickListener {
                if (Translation.has(this, code)) {
                    confirm("Delete ${Models.name(code)} translation?", "Delete") {
                        Translation.delete(this, code)
                        if (Translation.target(this) == code) Translation.choose(this, "")
                        redraw()
                    }
                } else {
                    Translation.download(this, listOf(code))
                    rows.forEach { it() }
                }
            }
            var last = -100
            rows.add {
                val percent = Translation.progress[code]
                val has = percent == null && Translation.has(this, code)
                val now = percent ?: if (has) -2 else -3
                if (now != last) {
                    val arrived = last >= 0 && has
                    last = now
                    val size = megabytes(Translation.size(code))
                    val stopped = if (percent == null && !has) Translation.paused(this, code) else null
                    card.hint.text = when {
                        has -> "Downloaded  \u00b7  $size"
                        percent == null -> if (stopped == null) size else "Paused at $stopped%  \u00b7  $size"
                        percent < 0 -> Stopped.why("translate:$code")
                        else -> "Downloading  \u00b7  $percent%"
                    }
                    bar.percent = percent ?: 0
                    bar.visibility = if (percent != null && percent >= 0) View.VISIBLE else View.GONE
                    chip.text = when {
                        has -> "Delete"
                        percent == null -> if (stopped == null) "Download" else "Resume"
                        percent < 0 -> "Retry"
                        else -> "$percent%"
                    }
                    ui.paint(chip, !has && percent == null)
                    if (arrived) fillHead()
                }
            }
        }
        if (here.isNotEmpty()) {
            ui.title(list, "Downloaded")
            here.forEach { row(it) }
        }
        if (away.isNotEmpty()) {
            ui.title(list, "All languages")
            away.forEach { row(it) }
        }
        if (found.isEmpty()) ui.note(list, "No language by that name")
        rows.forEach { it() }
    }
    ui.search(page, "Type to search languages") { fill(it) }
    ui.add(page, list)
    fill("")
    live.add { rows.forEach { it() } }
}

private fun size(dir: File): Long = dir.listFiles()?.sumOf { if (it.isDirectory) size(it) else it.length() } ?: 0L

private fun SettingsActivity.storage(page: LinearLayout) {
    val translation = size(Translation.dir(this))
    val speech = size(Models.dir(this)) - translation
    ui.card(page, "memory", "Speech models", "${speech / 1_000_000} MB")
    ui.card(page, "globe", "Translation", "${translation / 1_000_000} MB")
    ui.card(page, "download", "Free on this phone", "%.1f GB".format(filesDir.usableSpace / 1e9))
    if (speech + translation > 0) ui.actions(page, listOf("Delete all models" to {
        confirm("Delete every downloaded language and translation?", "Delete") {
            Models.dir(this).deleteRecursively()
            redraw()
        }
    }))
    ui.note(page, "Models are checked after downloading and kept where only Dictagram can read them.")
}
