package io.github.evilenor.dictagram

/** What a key is called aloud. No Android code, so CI can unit test it. */
internal object KeyNames {
    /** [written] is what the key writes now (with shift applied); signs with no sound of their own get a name. */
    fun letter(written: String): String = when {
        written == "zwnj" -> Tongue.tr("Half space")
        written == "\u0640" -> Tongue.tr("Tatweel")
        written.length == 1 && Suggest.mark(written[0]) ->
            Character.getName(written[0].code)?.lowercase(java.util.Locale.ROOT) ?: written
        else -> written
    }

    /** The dictation popup's buttons, in the order of `overlay::Hit` in the shared Rust code. */
    fun button(which: Int, language: String, stopped: Boolean, paused: Boolean, finishing: Boolean, into: String): String =
        when (which) {
            0 -> Tongue.tr("Settings")
            1 -> Tongue.format("Dictation language, %s", language.ifEmpty { Tongue.tr("detecting") })
            2 -> Tongue.tr(if (stopped) "Close" else if (finishing) "Finishing" else "Done, insert the text")
            3 -> Tongue.tr("Copy the text")
            4 -> Tongue.tr(if (paused) "Resume" else "Pause")
            5 -> Tongue.tr("Cancel dictation")
            6 -> if (into.isEmpty()) Tongue.tr("Translation off") else Tongue.format("Translating into %s", into)
            else -> ""
        }

    /**
     * [label] is the key's own, [written] what it writes now, [side] where a one-handed keyboard stands,
     * and [enter] what the text field made of the enter key.
     */
    fun of(act: Act, label: String, written: String, language: String, shift: Int, symbols: Boolean, page: Int,
        side: Int, enter: String): String = when (act) {
        Act.TEXT -> letter(written)
        Act.SPACE -> Tongue.format("Space, %s", language)
        Act.SHIFT -> Tongue.tr(when (shift) { 2 -> "Caps lock on"; 1 -> "Shift on"; else -> "Shift" })
        Act.DELETE -> Tongue.tr("Delete")
        Act.ENTER -> Tongue.tr(enter.replaceFirstChar { it.uppercase(java.util.Locale.ROOT) })
        Act.SYMBOLS -> Tongue.tr(if (symbols) "Letters" else "Numbers and symbols")
        Act.PAGE -> Tongue.tr(if (page == 0) "More symbols" else "Numbers and symbols")
        Act.EMOJI -> Tongue.tr("Emoji")
        Act.LANGUAGE -> Tongue.tr("Next language")
        Act.MIC -> Tongue.tr("Dictate")
        Act.SETTINGS -> Tongue.tr("Settings")
        Act.PASTE -> Tongue.tr("Clipboard")
        Act.TRANSLATE -> Tongue.tr("Translate")
        Act.LEFT -> Tongue.tr("Cursor left")
        Act.RIGHT -> Tongue.tr("Cursor right")
        Act.UP -> Tongue.tr("Cursor up")
        Act.DOWN -> Tongue.tr("Cursor down")
        Act.HAND -> Tongue.tr(when (label) {
            "onehand" -> if (side == 0) "One-handed keyboard" else "Full width keyboard"
            "left" -> "Move keys to the left"
            "right" -> "Move keys to the right"
            else -> "Full width keyboard"
        })
        Act.TOOLS -> Tongue.tr("Show toolbar")
        Act.SUGGEST -> label
        Act.CLIP -> Tongue.format("Paste %s", label)
        Act.SELECT_WORDS, Act.DELETE_SELECTED, Act.NONE -> ""
    }
}
