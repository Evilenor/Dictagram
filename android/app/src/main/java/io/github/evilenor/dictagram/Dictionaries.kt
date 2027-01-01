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
    /** a language with fewer than fifty thousand words written down: its whole list */
    private fun whole(code: String, size: Long, sha: String) = code to Source("$FREQUENCY$code/${code}_full.txt", size, sha)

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
        whole("af", 204757, "1bfd3b570997f2c66d24a41a9f9241aaa60f073a"),
        frequency("bg", 1004107, "672b6b6a68e886682b70d0a04a4384dc401e2dc5"),
        frequency("bn", 1119693, "262022f73e9356e78e8aef0010818389fea21f64"),
        frequency("bs", 608031, "a3d3b4bb255b716c198688bed55062963044b741"),
        frequency("ca", 564792, "66b25e30d7352aa864dfff77315ce788994b7fef"),
        frequency("cs", 656472, "ef626682b7e1144e0f6e87f7af899daf5327d256"),
        frequency("da", 616396, "39b5ed4551db1af22a7b7f9d8ba16439d85ab69b"),
        frequency("el", 1018575, "d715cf3a3482b240dca8b167569b9994f6601952"),
        frequency("et", 622378, "f390fa44a1263342f9197e56c3b7d28f84a2b8b8"),
        frequency("fi", 691168, "cfae68807bd2c44edf92f6c6d0d14b168d267e77"),
        frequency("gl", 569649, "fbe2f40a2d1355f40d425b569358f8d7a35622d3"),
        frequency("he", 792853, "09d76fbc0e6eec758c7fc091d99bb614e249cb5f"),
        whole("hi", 437828, "6036afb5137ab3caa4053418f8ad1f234a1bdcd6"),
        frequency("hr", 630560, "37104ef5d7a2472382034748b4309b59f7f7f04e"),
        frequency("hu", 698652, "bce49c8132e86172b8da313b02f892adfcb77adb"),
        whole("hy", 114628, "9d4ecaaa6c36e3e1720e958699d33ae70175ea4b"),
        frequency("id", 588873, "eb844ccaee6ff0a39d57d2776fc9a2782afed488"),
        frequency("is", 589971, "81676c3030c617c9edf71aeb06501964c78503e5"),
        // the publisher's Georgian list is Bulgarian read with the wrong code page: Georgian has none
        whole("kk", 80673, "9a287a8dc2c2662862742c1f31a4fbe33fa57c2a"),
        frequency("ko", 695053, "dd268851f03f056779d15ea9cda807f9aa07352f"),
        frequency("lt", 610944, "3e0bb4bb5f5d46aa5f7081dde392d36d35dc3cc2"),
        frequency("lv", 584732, "b5b6fc1aa4340a43f3bb896ab33e55ab69bdc4d0"),
        frequency("mk", 940584, "b4eda318af8854cc49d77fb25c8b08a512f7fc11"),
        frequency("ml", 1545908, "2e0898e60295667375694e88a40a2197d307486f"),
        frequency("ms", 545346, "12b3f13684fdae7ef959bf7c2f74eac618cca285"),
        frequency("nl", 650762, "103aa919e627e3e186aee3ade81d6ca6ebdfc652"),
        frequency("no", 601916, "e1b73feb5402cd8a0f3a8b5bce1248716b3e13ff"),
        frequency("pl", 676499, "b391cbc1f8d0de17b7e0f32878b573ffb9afbcf1"),
        frequency("ro", 654282, "2520a7124febca1abb18e2190dd4729a267032eb"),
        whole("si", 130608, "2d6dd1be26c045bc000f362b3801a41e99f1c826"),
        frequency("sk", 619553, "b70d02a62cc32610794c6c60cf5caaf97bc2c130"),
        frequency("sl", 619289, "5586c4529098c7f675a942bb3bfd7537e7e238b1"),
        frequency("sq", 564739, "5332885c953f9730629ece72991cdad49572804c"),
        frequency("sr", 641509, "5cff4c48824143fa82606d3768308f612ce659fd"),
        frequency("sv", 623913, "db32f8fa6703c983885c457ec58a42a1b73493c8"),
        whole("ta", 562582, "62260dad728f3b13bf9b0f992f42cf2d9965f663"),
        whole("te", 312669, "fc2e20fb91bcc70e834b8c0415281215a2fb0bf0"),
        whole("tl", 114024, "3319223cadb501e96c3df41c68dd1c5392780e82"),
        whole("ur", 120771, "2778dab5b47bdadd8c56df1d484d3c5a0946c9d0"),
        frequency("vi", 487058, "4d40d928ece7d813bb4328968ed8c32ccc4f08d9"),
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
        Emojis.delete(c, code)
    }

    fun download(c: Context, code: String) {
        val source = all[code] ?: return
        // the language's emoji names come along: a small file that lets a typed word offer its emoji
        Emojis.fetch(c, code)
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
                Stopped.note("dictionary:$code", e, dir(app).usableSpace)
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
