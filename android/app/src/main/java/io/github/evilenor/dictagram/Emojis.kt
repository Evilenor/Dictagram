package io.github.evilenor.dictagram

import android.content.Context
import android.graphics.Paint
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log
import java.io.File
import java.io.IOException
import java.net.URL
import java.util.concurrent.ConcurrentHashMap

/**
 * Every emoji, from Unicode's own list, and what each is called in the languages whose words were fetched.
 * The list ships in the app; the search words are small downloads, one per language (see android/emoji.py).
 */
internal object Emojis {
    private const val FROM = "https://raw.githubusercontent.com/Evilenor/Dictagram/" +
        "106a04a95192aa1de07085437cd1dd0a1c66d82e/android/emoji-words/"
    /** the most a search shows */
    private const val MOST = 60

    class Source(val size: Long, val sha: String)

    /** [names] is the emoji's name and then its other search words */
    class Named(val face: String, val names: List<String>) {
        val words = names.flatMap { it.split(' ') }
    }

    private var groups: List<List<String>> = emptyList()
    private var offered: Map<String, Source>? = null
    private val read = HashMap<String, List<Named>>()
    /** who is to be told when a language that is being read is there */
    private val waiting = HashMap<String, MutableList<() -> Unit>>()
    private val main by lazy { Handler(Looper.getMainLooper()) }

    /** language -> percent while downloading, -1 after a failure */
    val progress = ConcurrentHashMap<String, Int>()

    private fun asset(c: Context, name: String) = c.assets.open("emoji/$name").bufferedReader().use { it.readText() }

    /** The kinds of emoji, in Unicode's order. */
    fun groups(c: Context): List<List<String>> {
        if (groups.isEmpty()) {
            Tones.learn(asset(c, "toned.txt").trim().split(' '))
            groups = asset(c, "list.txt").lines().filter { it.isNotEmpty() }.map { it.split(' ') }
        }
        return groups
    }

    /** What there is to download for [code]; null when Unicode names no emoji in that language. */
    fun source(c: Context, code: String): Source? {
        val all = offered ?: asset(c, "sources.txt").lines().filter { it.isNotEmpty() }.associate {
            val (language, size, sha) = it.split(' ')
            language to Source(size.toLong(), sha)
        }.also { offered = it }
        return all[code]
    }

    private fun file(c: Context, code: String) = File(File(c.filesDir, "emoji").apply { mkdirs() }, code)
    fun has(c: Context, code: String) = file(c, code).exists()

    fun delete(c: Context, code: String) {
        file(c, code).delete()
        read.remove(code)
        progress.remove(code)
    }

    fun fetch(c: Context, code: String) {
        val source = source(c, code) ?: return
        if (has(c, code)) return
        val old = progress.put(code, 0)
        if (old != null && old >= 0) return
        val app = c.applicationContext
        Thread {
            try {
                val to = file(app, code)
                val part = File(to.path + ".part")
                if (part.length() > source.size) part.delete()
                Models.pull(URL(FROM + code), part, source.size) { progress[code] = it }
                if (part.length() != source.size) throw IOException("incomplete")
                if (Models.blobId(part) != source.sha) {
                    part.delete()
                    throw IOException("checksum mismatch")
                }
                if (!part.renameTo(to)) throw IOException("could not save")
                progress.remove(code)
            } catch (e: Exception) {
                Log.w("Dictagram", "emoji words $code: $e", e)
                Stopped.note("emoji:$code", e, app.filesDir.usableSpace)
                progress[code] = -1
            }
        }.start()
    }

    /** The words of [code] if they are in memory; if not they are read, and [ready] is called. Main thread. */
    fun words(c: Context, code: String, ready: () -> Unit): List<Named> {
        read[code]?.let { return it }
        waiting[code]?.let {
            if (ready !in it) it.add(ready)
            return emptyList()
        }
        if (!has(c, code)) return emptyList()
        waiting[code] = mutableListOf(ready)
        val from = file(c, code)
        Thread {
            var made: List<Named>? = null
            try {
                made = parse(code, from.readText())
            } catch (e: IOException) {
                Log.w("Dictagram", "emoji words $code: $e")
            }
            main.post {
                val told = waiting.remove(code)
                val words = made ?: return@post
                read[code] = words
                told?.forEach { it() }
            }
        }.start()
        return emptyList()
    }

    fun drop() = read.clear()

    fun parse(code: String, text: String): List<Named> = text.lineSequence().mapNotNull { line ->
        val tab = line.indexOf('\t')
        if (tab < 1) null
        else Named(line.substring(0, tab), line.substring(tab + 1).split('|').map { plain(Suggest.low(code, it)) })
    }.toList()

    /** words are compared without the half space that some type and some do not */
    private fun plain(text: String) = text.replace("\u200c", "")

    /**
     * Emoji with a word beginning with each word of [query] (already in lower case): the exact name first,
     * then an exact search word, then names that begin so.
     */
    fun search(all: List<Named>, query: String): List<String> {
        val asked = plain(query).split(' ').filter { it.isNotEmpty() }
        if (asked.isEmpty()) return emptyList()
        val whole = asked.joinToString(" ")
        val ranked = List(4) { ArrayList<String>() }
        for (one in all) {
            if (!asked.all { start -> one.words.any { it.startsWith(start) } }) continue
            ranked[when {
                one.names[0] == whole -> 0
                whole in one.names -> 1
                one.names[0].startsWith(whole) -> 2
                else -> 3
            }].add(one.face)
        }
        return ranked.flatten().distinct().take(MOST)
    }

    /** The emoji that [word] (in lower case) names, for the row above the keys; null when none does. */
    fun meant(all: List<Named>, word: String): String? {
        val said = plain(word)
        if (said.isEmpty()) return null
        // two letters are a word in Arabic or Indian writing, but "on" or "ok" in Latin, Greek and Cyrillic
        val short = said[0] < '\u0530'
        if (said.length < if (short) 3 else 2) return null
        all.firstOrNull { it.names[0] == said }?.let { return it.face }
        // the other search words are loose, and a short one of those names too much: "you", "can"
        if (short && said.length < 4) return null
        return all.firstOrNull { said in it.names }?.face
    }

    private fun list(c: Context, key: String) =
        (Models.prefs(c).getString(key, "") ?: "").split(' ').filter { it.isNotEmpty() }

    fun recent(c: Context) = list(c, "emoji_recent")

    fun keep(c: Context, face: String) {
        val all = listOf(face) + recent(c).filter { it != face }
        Models.prefs(c).edit().putString("emoji_recent", all.take(32).joinToString(" ")).apply()
    }

    /** The skin tone picked for a hand or a person stays that emoji's. */
    fun keepTone(c: Context, face: String) {
        val rest = list(c, "emoji_tones").filter { Tones.base(it) != Tones.base(face) }
        val all = if (face == Tones.base(face)) rest else rest + face
        Models.prefs(c).edit().putString("emoji_tones", all.joinToString(" ")).apply()
    }

    /** [faces] as they were last picked: each hand and person in its tone. */
    fun toned(c: Context, faces: List<String>): List<String> {
        groups(c)
        val picked = list(c, "emoji_tones").associateBy { Tones.base(it) }
        return faces.map { picked[it] ?: it }
    }

    /** An older Android has no picture for the newest ones: those are left out. */
    fun drawn(faces: List<String>): List<String> {
        if (Build.VERSION.SDK_INT < 23) return faces
        val paint = Paint()
        return faces.filter { paint.hasGlyph(it) }
    }
}
