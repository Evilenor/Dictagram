package io.github.evilenor.dictagram

import android.content.Context
import android.widget.LinearLayout
import java.io.IOException
import java.util.Locale

/**
 * The app's own language. A page's words are looked up by their English selves in assets/ui/<code>.tsv,
 * so the code stays readable and a word not yet translated shows in English.
 */
object Tongue {
    /** the languages the pages are written in, each by its own name */
    val LANGUAGES = listOf("en" to "English", "fa" to "فارسی")

    @Volatile private var table = emptyMap<String, String>()
    @Volatile var code = "en"
        private set

    val rtl get() = code == "fa" || code == "ar"

    /** letters that join: spacing them out would pull a word apart */
    val joined get() = rtl

    /** What was chosen, or else the phone's own language where the pages have it. */
    fun pick(chosen: String, phone: String): String {
        val have = LANGUAGES.map { it.first }
        return listOf(chosen, phone).firstOrNull { it in have } ?: "en"
    }

    fun load(context: Context) {
        val next = pick(Models.prefs(context).getString("appLanguage", "") ?: "", Locale.getDefault().language)
        table = if (next == "en") emptyMap() else try {
            context.assets.open("ui/$next.tsv").bufferedReader().use { parse(it.readText()) }
        } catch (e: IOException) {
            emptyMap()
        }
        code = next
    }

    /** One pair a line, English then a tab then the translation; # starts a comment. */
    fun parse(text: String): Map<String, String> = text.lineSequence()
        .map { it.trimEnd('\r') }
        .filter { !it.startsWith("#") && it.indexOf('\t') > 0 }
        .associate { it.substringBefore('\t') to it.substringAfter('\t') }

    fun tr(english: String) = table[english] ?: english

    /** A sentence with numbers or names in it, the digits in the chosen language's own. */
    fun format(english: String, vararg parts: Any): String = String.format(Locale(code), tr(english), *parts)
}

/** The choice of the pages' language: the first thing the setup asks, and a row on About. */
internal fun SettingsActivity.languageChoice(into: LinearLayout) {
    ui.chips(into, Tongue.LANGUAGES, { Tongue.code }, key = "appLanguage") { picked ->
        if (picked != Tongue.code) {
            Models.prefs(this).edit().putString("appLanguage", picked).apply()
            Tongue.load(this)
            recreate()
        }
    }
}
