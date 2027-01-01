package io.github.evilenor.dictagram

import android.app.ActivityManager
import android.content.Context
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import java.io.File
import java.util.Locale
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors

/**
 * Whose words get translated into [to]. A speech model covers a family of languages (Turkish comes with
 * Azerbaijani, English with Russian and Ukrainian), so what can be heard says little about what this person
 * speaks: the languages on their keyboard say it. Only when those name nothing else is it what can be heard.
 */
internal fun spokenFrom(to: String, typed: List<String>, heard: List<String>): List<String> =
    typed.filter { it != to }.ifEmpty { heard.filter { it != to } }

/** "Russian, Ukrainian and Azerbaijani" */
internal fun listed(names: List<String>) =
    if (names.size < 2) names.joinToString("")
    else names.dropLast(1).joinToString(Tongue.tr(", ")) + Tongue.tr(" and ") + names.last()

/** The translation packs (dkaraush/tinytranslate, run on the phone): which are needed, and fetching them. */
object Translation {
    private const val SOURCE =
        "https://raw.githubusercontent.com/dkaraush/tinytranslate/$TRANSLATE_COMMIT/models/"
    private val packs by lazy { TRANSLATE_PACKS.associateBy { it.name } }

    /** every language that can be translated from and into, by its English name */
    val languages: List<String> by lazy {
        packs.keys.filter { it.endsWith("_out.ttpack") }.map { it.removeSuffix("_out.ttpack") }
            .sortedBy { Locale(it).getDisplayLanguage(Locale.ENGLISH) }
    }

    /** language -> percent while it waits or downloads, [FAILED] after it stopped */
    val progress = ConcurrentHashMap<String, Int>()
    const val FAILED = -1
    // one at a time: the first one also brings the translator, which the others share
    private val queue = Executors.newSingleThreadExecutor()
    private const val ENGINE = "core.ttpack"

    fun dir(c: Context) = File(Models.dir(c), "translate").apply { mkdirs() }
    fun target(c: Context) = Models.prefs(c).getString("translate", "") ?: ""

    fun choose(c: Context, code: String) = Models.prefs(c).edit().putString("translate", code).apply()

    private fun onPhone(c: Context, name: String) = File(dir(c), name).exists()

    /** what one language is made of: enough to translate both from it and into it */
    private fun parts(code: String) = listOf("", "_in", "_out").mapNotNull { packs["$code$it.ttpack"] }

    fun has(c: Context, code: String) = onPhone(c, ENGINE) && parts(code).all { onPhone(c, it.name) }

    /** bytes of one language, without the shared translator */
    fun size(code: String) = parts(code).sumOf { it.size }

    val engineSize get() = packs[ENGINE]?.size ?: 0L

    fun hasEngine(c: Context) = onPhone(c, ENGINE)

    /** the English name, and the language's own name for itself */
    fun label(code: String): String {
        val shown = Models.name(code)
        val own = Locale(code).getDisplayLanguage(Locale(code))
        return if (own.isEmpty() || own.equals(shown, true)) shown else "$shown  \u00b7  $own"
    }

    fun ready(c: Context, from: String, to: String) =
        from != to && from.isNotEmpty() && to.isNotEmpty() && Languages.needed(from, to).all { onPhone(c, it) }

    /** the languages that are wholly on the phone */
    fun installed(c: Context) = languages.filter { has(c, it) }

    /** how this person wants translations into [to] to sound, see [Languages.mask] */
    fun mask(c: Context, to: String): Int {
        val p = Models.prefs(c)
        return Languages.mask(to, p.getString("trSpeaker", "") ?: "", p.getString("trListener", "") ?: "",
            p.getString("trTone", "") ?: "", p.getString("trForm.$to", "0")?.toIntOrNull() ?: 0)
    }

    /** a small phone translates only once the speaking is over, and with the quick search */
    fun weak(c: Context) = Runtime.getRuntime().availableProcessors() <= 4 ||
        (c.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager).isLowRamDevice

    /** how many readings the translator weighs: more reads better and takes longer */
    fun beam(c: Context) = when (Models.prefs(c).getString("trQuality", "auto")) {
        "fast" -> 1
        "best" -> 4
        else -> if (weak(c)) 1 else 2
    }

    fun threads() = (Runtime.getRuntime().availableProcessors() / 2).coerceIn(1, 4)

    /**
     * The languages a translation into [to] is made between: what this person speaks (or English, or Persian,
     * for typed text going back) and, last, [to] itself.
     */
    fun pair(c: Context, to: String): List<String> {
        if (to.isEmpty()) return emptyList()
        val chosen = Models.prefs(c).getString("speech", "") ?: ""
        val typed = Layouts.chosen(Models.prefs(c).getString("boards", "en,fa") ?: "en,fa").map { it.code }
        val spoken = if (chosen.isNotEmpty()) listOf(chosen) else spokenFrom(to, typed, Models.installed(c))
        val from = spoken.filter { it != to && it in languages }
            .ifEmpty { listOf(phone().takeIf { it != to && it in languages } ?: Languages.other(to, to)) }
        return from.distinct() + to
    }

    /** the phone's own language, under the code the packs use (Android still gives some by their old one) */
    private fun phone() = when (val code = Locale.getDefault().language) {
        "iw" -> "he"
        "in" -> "id"
        else -> code
    }

    /**
     * The language the screen is read in: the one picked for it, else the one translated into, else one on the
     * phone that is not English (an English phone is the usual case for someone who reads another language).
     */
    fun screenTarget(c: Context): String {
        val here = installed(c)
        return Models.prefs(c).getString("screenTo", "").orEmpty().takeIf { it in here }
            ?: target(c).takeIf { it.isNotEmpty() }
            ?: here.firstOrNull { it != "en" }
            ?: phone()
    }

    /** what to offer before anything is downloaded: what this person speaks, what the phone is in, English */
    fun suggested(c: Context) =
        (Models.installed(c) + phone() + "en").filter { it in languages }.distinct().take(3)

    /** those of [codes] with a pack of their own still to fetch; the translator they share does not count */
    fun missing(c: Context, codes: List<String>) = codes.filter { code -> parts(code).any { !onPhone(c, it.name) } }

    /** where an interrupted download of [code] stands, in percent; null when none of its own packs was started */
    fun paused(c: Context, code: String): Int? {
        // the translator is shared: half of it alone does not make this language a started one
        if (parts(code).none { onPhone(c, it.name) || Models.kept(dir(c), it) > 0 }) return null
        val wanted = lacking(c, listOf(code))
        if (wanted.isEmpty()) return null
        val done = parts(code).filter { onPhone(c, it.name) }.sumOf { it.size }
        val here = done + wanted.sumOf { Models.kept(dir(c), it) }
        return (here * 100 / (done + wanted.sumOf { it.size })).toInt().coerceIn(0, 99)
    }

    /** what is still to fetch for these languages, the translator included */
    fun lacking(c: Context, codes: List<String>): List<Pack> =
        (listOfNotNull(packs[ENGINE]) + codes.flatMap { parts(it) }).distinct().filter { !onPhone(c, it.name) }

    fun download(c: Context, codes: List<String>) {
        val app = c.applicationContext
        for (code in codes) {
            if ((progress[code] ?: FAILED) >= 0) continue
            progress[code] = 0
            queue.execute {
                try {
                    val wanted = lacking(app, listOf(code))
                    // what of this language is here already counts, so that a resumed download does not start at 0%
                    var done = parts(code).filter { onPhone(app, it.name) }.sumOf { it.size }
                    val total = (done + wanted.sumOf { it.size }).coerceAtLeast(1)
                    for (pack in wanted) {
                        Models.fetch(dir(app), pack, listOf(SOURCE)) { percent ->
                            progress[code] = ((done + pack.size * percent / 100) * 100 / total).toInt()
                        }
                        done += pack.size
                    }
                    progress.remove(code)
                } catch (e: Exception) {
                    Log.w("Dictagram", "translation download: $e", e)
                    Stopped.note("translate:$code", e, dir(app).usableSpace)
                    progress[code] = FAILED
                }
            }
        }
    }

    fun delete(c: Context, code: String) {
        parts(code).forEach { File(dir(c), it.name).delete() }
        // the translator is of no use without a language
        if (dir(c).list()?.all { it == ENGINE } == true) File(dir(c), ENGINE).delete()
    }
}

/** Translates on its own thread, so typing and listening never wait for it. Text stays in memory only. */
class Translator(private val context: Context) {
    private val worker = HandlerThread("translate").apply { start() }
    private val thread = Handler(worker.looper)
    private val main = Handler(Looper.getMainLooper())
    private var handle = 0L // translate thread only
    private var pair = "" // translate thread only
    private var waiting: Runnable? = null // main thread only

    val weak = Translation.weak(context)

    // the model gives its memory back after two idle minutes
    private val unload = Runnable { close() }

    private fun close() {
        if (handle != 0L) Native.translatorClose(handle)
        handle = 0L
        pair = ""
    }

    private fun job(from: String, to: String, text: String, quick: Boolean, done: (String?) -> Unit) = Runnable {
        val out = try {
            val before = SystemClock.uptimeMillis()
            val loading = pair != "$from-$to"
            if (loading) {
                close()
                handle = Native.translatorOpen(Translation.dir(context).path, from, to, Translation.threads())
                pair = "$from-$to"
            }
            val beam = Translation.beam(context)
            Native.translate(handle, text, if (quick) minOf(beam, 2) else beam, Translation.mask(context, to)).also {
                // numbers only, never the words: how fast this phone is
                val took = SystemClock.uptimeMillis() - before
                Log.i("Dictagram", "translate $from-$to: ${text.length} chars, $took ms, loaded now: $loading")
            }
        } catch (e: RuntimeException) {
            Log.w("Dictagram", "translate $from-$to: ${e.message}")
            null
        }
        thread.removeCallbacks(unload)
        thread.postDelayed(unload, 120_000)
        main.post { done(out) }
    }

    /** [done] runs on the main thread with the translation, or null if it could not be made. */
    fun translate(from: String, to: String, text: String, done: (String?) -> Unit) {
        waiting?.let { thread.removeCallbacks(it) }
        waiting = null
        thread.post(job(from, to, text, false, done))
    }

    /** For words still being spoken: a newer text replaces one that has not been started. */
    fun preview(from: String, to: String, text: String, done: (String?) -> Unit) {
        waiting?.let { thread.removeCallbacks(it) }
        waiting = job(from, to, text, true, done).also { thread.post(it) }
    }

    fun drop() {
        thread.removeCallbacks(unload)
        thread.post(unload)
    }

    fun release() {
        thread.removeCallbacksAndMessages(null)
        thread.post(unload)
        worker.quitSafely()
    }
}
