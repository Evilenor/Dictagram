package io.github.evilenor.dictagram

/** What a key is called aloud. No Android code, so CI can unit test it. */
internal object KeyNames {
    /** [written] is what the key writes now (with shift applied); signs with no sound of their own get a name. */
    fun letter(written: String): String = when {
        written == "zwnj" -> "Half space"
        written == "\u0640" -> "Tatweel"
        written.length == 1 && Suggest.mark(written[0]) ->
            Character.getName(written[0].code)?.lowercase(java.util.Locale.ROOT) ?: written
        else -> written
    }

    /** The dictation popup's buttons, in the order of `overlay::Hit` in the shared Rust code. */
    fun button(which: Int, language: String, stopped: Boolean, paused: Boolean, finishing: Boolean, into: String): String =
        when (which) {
            0 -> "Settings"
            1 -> "Dictation language, ${language.ifEmpty { "detecting" }}"
            2 -> if (stopped) "Close" else if (finishing) "Finishing" else "Done, insert the text"
            3 -> "Copy the text"
            4 -> if (paused) "Resume" else "Pause"
            5 -> "Cancel dictation"
            6 -> if (into.isEmpty()) "Translation off" else "Translating into $into"
            else -> ""
        }

    /**
     * [label] is the key's own, [written] what it writes now, [side] where a one-handed keyboard stands,
     * and [enter] what the text field made of the enter key.
     */
    fun of(act: Act, label: String, written: String, language: String, shift: Int, symbols: Boolean, page: Int,
        side: Int, enter: String): String = when (act) {
        Act.TEXT -> letter(written)
        Act.SPACE -> "Space, $language"
        Act.SHIFT -> when (shift) { 2 -> "Caps lock on"; 1 -> "Shift on"; else -> "Shift" }
        Act.DELETE -> "Delete"
        Act.ENTER -> enter.replaceFirstChar { it.uppercase(java.util.Locale.ROOT) }
        Act.SYMBOLS -> if (symbols) "Letters" else "Numbers and symbols"
        Act.PAGE -> if (page == 0) "More symbols" else "Numbers and symbols"
        Act.EMOJI -> "Emoji"
        Act.LANGUAGE -> "Next language"
        Act.MIC -> "Dictate"
        Act.SETTINGS -> "Settings"
        Act.PASTE -> "Clipboard"
        Act.TRANSLATE -> "Translate"
        Act.LEFT -> "Cursor left"
        Act.RIGHT -> "Cursor right"
        Act.UP -> "Cursor up"
        Act.DOWN -> "Cursor down"
        Act.HAND -> when (label) {
            "onehand" -> if (side == 0) "One-handed keyboard" else "Full width keyboard"
            "left" -> "Move keys to the left"
            "right" -> "Move keys to the right"
            else -> "Full width keyboard"
        }
        Act.TOOLS -> "Show toolbar"
        Act.SUGGEST -> label
        Act.CLIP -> "Paste $label"
        Act.SELECT_WORDS, Act.DELETE_SELECTED, Act.NONE -> ""
    }
}
