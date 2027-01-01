package io.github.evilenor.dictagram

import android.content.Context
import java.util.Locale

/** Spoken punctuation and edits: whose phrases are listened for. The engine carries them out. */
object Commands {
    fun on(c: Context) = Models.prefs(c).getBoolean("voiceCommands", true)
    fun live(c: Context) = on(c) && Models.prefs(c).getBoolean("liveCommands", true)

    /** The person's speech languages, the one the keyboard is typing in front. */
    fun mine(c: Context): List<String> {
        val prefs = Models.prefs(c)
        val forced = prefs.getString("speech", "") ?: ""
        return first(board(c), if (forced.isEmpty()) Models.installed(c) else listOf(forced))
    }

    fun board(c: Context) = (Models.prefs(c).getString("board", null) ?: Locale.getDefault().language).substringBefore('-')

    /** [languages] with [board] in front, when it is one of them. */
    fun first(board: String, languages: List<String>) = languages.sortedBy { it != board }

    /** English and [mine]; the first of [mine] comes last, so that it wins a phrase two share. */
    fun heard(mine: List<String>) = (mine.filter { it != "en" } + "en").reversed().joinToString(",")

    /** What the recognizer is told to listen for: nothing when commands are off. */
    fun heard(c: Context) = if (on(c)) heard(mine(c)) else ""
}
