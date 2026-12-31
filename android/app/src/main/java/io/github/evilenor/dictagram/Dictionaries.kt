package io.github.evilenor.dictagram

import android.app.ActivityManager
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.util.Log
import java.io.File
import java.io.IOException
import java.net.URL
import java.util.concurrent.ConcurrentHashMap

/**
 * The word lists behind the suggestions: one per language, downloaded when asked for, checked,
 * and read in the background. What the person types is learned here and never leaves the phone.
 */
object Dictionaries {
    class Source(val url: String, val size: Long, val sha: String)

    private const val FREQUENCY = "https://raw.githubusercontent.com/hermitdave/FrequencyWords/" +
        "525f9b560de45753a5ea01069454e72e9aa541c6/content/2018/"
    private const val OWN = "https://raw.githubusercontent.com/Evilenor/Dictagram/" +
        "3c6ccc9ec13ce8bb4e2beb9b5781dd2964a88723/android/dictionaries/"

    private fun frequency(code: String, size: Long, sha: String) = code to Source("$FREQUENCY$code/${code}_50k.txt", size, sha)

    /** sizes and git blob ids, as the publishers' repositories give them */
    val all: Map<String, Source> = mapOf(
        frequency("en", 622749, "bbf5fa991058ff642732784b31af023f66462e1d"),
        frequency("fa", 764003, "22455fa993ab2a54304d33d9c76102b55d2d1619"),
        "az" to Source(OWN + "az_50k.txt", 822943, "31af51ca35fd0d4c124beac5979b8938ba117825"),
        frequency("tr", 711935, "b246f05e961667af0cdad9fa78caf605d1ea5f20"),
        frequency("ar", 805779, "3dabab93d6bca73d1eec9a6ff91c4d85ee37aab3"),
        frequency("ru", 998861, "fa4412020b6409b90a45c1278d07e98812b544e2"),
        frequency("uk", 887259, "b5c607e7fe06c4ea1f3456a1a41f35f005b0a236"),
        frequency("de", 662497, "f4addcc9aafb4ddf710cc20694f2cfd90283a775"),
        frequency("fr", 653452, "884ac1763d0791b2d79ec9f07edc68751e012319"),
        frequency("es", 658626, "bc78eb9f7dab5c1c83a43b80914447747b91b97a"),
        frequency("it", 653205, "e73d1900784da088d74697350c9cb21210f4dcdd"),
        frequency("pt", 652361, "9f71ace9efc9b003c4fc8948c7dc24c42e7b7000"),
    )

    /** language -> percent while downloading, -1 after a failure */
    val progress = ConcurrentHashMap<String, Int>()

    private val main = Handler(Looper.getMainLooper())
    /**
     * The lists in memory, the one used longest ago first, so that changing between two languages does not
     * read them again. Touched on the main thread only.
     */
    private val loaded = LinkedHashMap<String, Lexicon>(4, 0.75f, true)
    private var loading: String? = null
    private var own: Learned? = null
    private val saving = Any()

    private fun dir(c: Context) = File(c.filesDir, "dictionaries").apply { mkdirs() }
    private fun file(c: Context, code: String) = File(dir(c), "$code.txt")
    fun has(c: Context, code: String) = file(c, code).exists()

    fun delete(c: Context, code: String) {
        file(c, code).delete()
        loaded.remove(code)
    }

    fun download(c: Context, code: String) {
        val source = all[code] ?: return
        val old = progress.put(code, 0)
        if (old != null && old >= 0) return
        val app = c.applicationContext
        Thread {
            try {
                val part = File(dir(app), "$code.part")
                if (part.length() > source.size) part.delete()
                Models.pull(URL(source.url), part, source.size) { progress[code] = it }
                if (part.length() != source.size) throw IOException("incomplete")
                if (Models.blobId(part) != source.sha) {
                    part.delete()
                    throw IOException("checksum mismatch")
                }
                if (!part.renameTo(file(app, code))) throw IOException("could not save")
                progress.remove(code)
            } catch (e: Exception) {
                Log.w("Dictagram", "dictionary $code: $e", e)
                progress[code] = -1
            }
        }.start()
    }

    /** The words of [board]'s language if they are in memory; if not they are read, and [ready] is called. */
    fun lexicon(c: Context, board: Board, ready: () -> Unit): Lexicon? {
        val code = board.code
        loaded[code]?.let { return it }
        if (loading == code || !has(c, code)) return null
        loading = code
        val from = file(c, code)
        // a phone that is short of memory holds one list only
        val keep = if ((c.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager).isLowRamDevice) 1 else 3
        Thread {
            var made: Lexicon? = null
            val start = System.currentTimeMillis()
            try {
                made = from.useLines { Lexicon(Suggest.parse(code, it), Suggest.neighbours(board)) }
            } catch (e: Exception) {
                Log.w("Dictagram", "dictionary $code: $e", e)
            }
            main.post {
                if (loading == code) loading = null
                val words = made ?: return@post
                loaded[code] = words
                while (loaded.size > keep) loaded.remove(loaded.keys.first())
                Log.i("Dictagram", "dictionary $code: ${words.size} words in ${System.currentTimeMillis() - start} ms")
                ready()
            }
        }.start()
        return null
    }

    /** gives the memory back; the next word typed reads its list again */
    fun drop() {
        loaded.clear()
    }

    private fun learnedFile(c: Context) = File(c.filesDir, "learned.tsv")

    @Synchronized
    fun learned(c: Context): Learned = own ?: Learned().also {
        try {
            if (learnedFile(c).exists()) it.read(learnedFile(c).readText())
        } catch (e: IOException) {
            Log.w("Dictagram", "learned: $e")
        }
        own = it
    }

    /** writes what was learned, off the main thread */
    fun save(c: Context) {
        val words = own ?: return
        if (!words.dirty) return
        words.dirty = false
        val to = learnedFile(c)
        val part = File(c.filesDir, "learned.tmp")
        Thread {
            synchronized(saving) {
                try {
                    part.writeText(words.dump())
                    if (!part.renameTo(to)) throw IOException("could not save")
                } catch (e: IOException) {
                    Log.w("Dictagram", "learned: $e")
                }
            }
        }.start()
    }

    fun forget(c: Context) {
        learned(c).clear()
        save(c)
    }
}
