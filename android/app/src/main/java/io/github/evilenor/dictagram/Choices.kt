package io.github.evilenor.dictagram

import android.view.inputmethod.EditorInfo

/** Does the enter key of this field do something with the words (send, search, go)? A new line or "done" is not sending. */
internal fun sendsOnEnter(imeOptions: Int) = imeOptions and EditorInfo.IME_FLAG_NO_ENTER_ACTION == 0 &&
    when (imeOptions and EditorInfo.IME_MASK_ACTION) {
        EditorInfo.IME_ACTION_SEND, EditorInfo.IME_ACTION_SEARCH, EditorInfo.IME_ACTION_GO -> true
        else -> false
    }

/** How much bigger or smaller than usual the dictation popup is drawn. */
internal fun panelScale(size: String) = when (size) {
    "small" -> 0.88f
    "large" -> 1.12f
    else -> 1f
}

/**
 * The choices "Reset all settings" puts back: how it behaves and looks. Not what was set up (the
 * languages), not what was kept (history, pins, emoji) and not what guards privacy or the network
 * (history, recordings, learned words, clipboard, automatic updates): reset must never turn those on again.
 */
internal val RESETTABLE = listOf(
    // dictation
    "speech", "mixed", "silence", "sounds", "muteOthers", "unload", "speed", "paragraphs", "noPeriod",
    "latinDigits", "sendAfter", "voiceCommands", "liveCommands", "sayIn", "panelShows", "panelSize",
    // translation and files
    "translate", "keepOriginal", "livePreview", "screenTo", "trListener", "trQuality", "trSpeaker", "trTone",
    "subStyle", "fileBoth", "fileInto", "fileLanguage",
    // keyboard
    "numbers", "keyHints", "arrows", "keyHeight", "oneHand", "oneHandSide", "floating", "floatAcross", "floatUp",
    "popups", "haptics", "vibration", "sound", "keyVolume", "autoCaps", "quickPeriod", "longPress", "theme",
    "animations", "swipe", "suggestions", "emojiOffer", "autocorrect",
)
