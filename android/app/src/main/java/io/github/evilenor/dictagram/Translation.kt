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

    /** percent while downloading; [IDLE] or [FAILED] otherwise */
    @Volatile var progress = -2
        private set
    const val IDLE = -2
    const val FAILED = -1

    fun dir(c: Context) = File(Models.dir(c), "translate").apply { mkdirs() }
    fun target(c: Context) = Models.prefs(c).getString("translate", "") ?: ""

    fun choose(c: Context, code: String) {
        Models.prefs(c).edit().putString("translate", code).apply()
        if (progress == FAILED) progress = IDLE
    }

    private fun has(c: Context, name: String) = File(dir(c), name).exists()

    fun ready(c: Context, from: String, to: String) =
        from != to && from.isNotEmpty() && to.isNotEmpty() && Languages.needed(from, to).all { has(c, it) }

    /** the targets whose packs are on the phone */
    fun installed(c: Context) = languages.filter { has(c, "${it}_out.ttpack") }

    /** What is still to fetch to translate what this person speaks into [to], and typed text back. */
    fun missing(c: Context, to: String): List<Pack> {
        if (to.isEmpty()) return emptyList()
        val chosen = Models.prefs(c).getString("speech", "") ?: ""
        val spoken = if (chosen.isNotEmpty()) listOf(chosen) else Models.installed(c)
        val back = Languages.other(to, to)
        val directions = (spoken + back).filter { it != to && it in languages }.map { it to to } + (to to back)
        return directions.flatMap { Languages.needed(it.first, it.second) }.distinct()
            .filter { !has(c, it) }.mapNotNull { packs[it] }
    }

    fun download(c: Context, to: String) {
        synchronized(this) {
            if (progress >= 0) return
            progress = 0
        }
        val app = c.applicationContext
        Thread {
            try {
                val wanted = missing(app, to)
                val total = wanted.sumOf { it.size }.coerceAtLeast(1)
                var done = 0L
                for (pack in wanted) {
                    Models.fetch(dir(app), pack, listOf(SOURCE)) { percent ->
                        progress = ((done + pack.size * percent / 100) * 100 / total).toInt()
                    }
                    done += pack.size
                }
                progress = IDLE
            } catch (e: Exception) {
                Log.w("Dictagram", "translation download: $e", e)
                progress = FAILED
            }
        }.start()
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
    private val cores = Runtime.getRuntime().availableProcessors()

    /** a small phone translates only once the speaking is over, with the quick search */
    val weak = cores <= 4 ||
        (context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager).isLowRamDevice

    // the model gives its memory back after two idle minutes
    private val unload = Runnable { close() }

    private fun close() {
        if (handle != 0L) Native.translatorClose(handle)
        handle = 0L
        pair = ""
    }

    private fun job(from: String, to: String, text: String, done: (String?) -> Unit) = Runnable {
        val out = try {
            val before = SystemClock.uptimeMillis()
            val loading = pair != "$from-$to"
            if (loading) {
                close()
                handle = Native.translatorOpen(Translation.dir(context).path, from, to, (cores / 2).coerceIn(1, 4))
                pair = "$from-$to"
            }
            Native.translate(handle, text, if (weak) 1 else 2).also {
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
        thread.post(job(from, to, text, done))
    }

    /** For words still being spoken: a newer text replaces one that has not been started. */
    fun preview(from: String, to: String, text: String, done: (String?) -> Unit) {
        waiting?.let { thread.removeCallbacks(it) }
        waiting = job(from, to, text, done).also { thread.post(it) }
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
