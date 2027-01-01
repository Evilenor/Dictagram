package io.github.evilenor.dictagram

import android.graphics.Bitmap

/** The Rust core (android/native). A speech handle must stay on one thread. */
object Native {
    init { System.loadLibrary("dictagram_android") }

    external fun open(dir: String): Long
    external fun close(speech: Long)
    external fun start(speech: Long, forced: String, first: String)
    external fun language(speech: Long, forced: String)
    external fun feed(speech: Long, pcm: ShortArray, n: Int): String
    external fun spoken(speech: Long): String
    external fun finish(speech: Long, noPeriod: Boolean, latinDigits: Boolean): String
    /** [quick] and [stream]: how hard the recognizer works, see [Pace] */
    /** [mine]: your languages, best first. [commands]: whose spoken commands are heard ("" for none);
     *  [live]: they happen while the words are still coming */
    external fun configure(speech: Long, words: String, paragraphs: Boolean, mixed: Boolean, quick: Boolean, stream: Boolean,
        mine: String, commands: String, live: Boolean, latinDigits: Boolean)
    /** a finished text as dictation types it: the choices about the last full stop, the digits and commands */
    external fun tidy(text: String, noPeriod: Boolean, latinDigits: Boolean, commands: String): String
    /** what can be said in [code]: see native/src/lib.rs */
    external fun commandList(code: String): String
    /** one piece of a file at [rate]: see native/src/lib.rs */
    external fun transcribe(speech: Long, pcm: ShortArray, n: Int, rate: Int, forced: String, hint: String): String
    external fun subtitles(words: String, format: String, style: String): String
    /** the subtitle lines to correct by hand, and a file made from them: see native/src/lib.rs */
    external fun cues(words: String, style: String): String
    external fun renderCues(cues: String, format: String): String
    external fun cancel(speech: Long)
    external fun translatorOpen(dir: String, from: String, to: String, threads: Int): Long
    /** [mask]: how it should sound, see [Languages.mask] */
    external fun translate(translator: Long, text: String, beam: Int, mask: Int): String
    external fun translatorClose(translator: Long)
    external fun panelNew(): Long
    external fun panelDraw(
        panel: Long, state: String, message: String, level: Float, age: Float, ms: Int, paused: Boolean, finishing: Boolean,
        copied: Boolean, motion: Boolean, scale: Float, width: Float, lines: Float, into: String, code: String,
        translated: String, bitmap: Bitmap,
    ): Int
    /** every button of the last frame as "which,x,y,wide,high;" */
    external fun panelHits(panel: Long): String
}
