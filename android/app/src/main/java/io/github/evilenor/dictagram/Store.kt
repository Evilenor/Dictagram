package io.github.evilenor.dictagram

import android.content.Context
import android.util.Log
import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.io.IOException

/** One dictation: what was typed and, for the latest few, the recording beside it. */
class Entry(val time: Long, var language: String, var text: String, var star: Boolean, var audio: String = "") {
    /** what its card is known by: the recording stays when the words change */
    val key get() = audio.ifEmpty { "$time" }
}

/**
 * Keeps the newest [keepAudio] recordings and every starred one, and at most [most] unstarred entries
 * ([list] is newest first). Answers the recordings that are to be deleted. The same rule as on Windows.
 */
internal fun trimHistory(list: MutableList<Entry>, most: Int, keepAudio: Int): List<String> {
    val gone = ArrayList<String>()
    var recordings = 0
    var entries = 0
    val each = list.iterator()
    while (each.hasNext()) {
        val entry = each.next()
        if (entry.star) continue
        if (entry.audio.isNotEmpty() && ++recordings > keepAudio) {
            gone.add(entry.audio)
            entry.audio = ""
        }
        // an entry with no words is only there for its recording
        if (entry.text.isEmpty() && entry.audio.isEmpty() || ++entries > most) {
            if (entry.audio.isNotEmpty()) gone.add(entry.audio)
            each.remove()
        }
    }
    return gone
}

/**
 * What was dictated, in the app's private storage (left out of backups): the words and, for the latest
 * few, the sound. Never from password or incognito fields.
 */
object History {
    private const val MOST = 500
    private var entries: ArrayList<Entry>? = null

    private fun file(c: Context) = File(c.filesDir, "history.jsonl")

    fun on(c: Context) = Models.prefs(c).getBoolean("history", true)

    /** how many recordings are kept, besides the starred ones */
    fun keepAudio(c: Context) = Models.prefs(c).getString("keepAudio", "5")?.toIntOrNull() ?: 5

    fun recordings(c: Context) = File(c.filesDir, "recordings")

    fun recording(c: Context, entry: Entry): File? =
        if (entry.audio.isEmpty()) null else File(recordings(c), entry.audio).takeIf { it.isFile }

    /** the recording waiting while the person chooses where to save it */
    @Volatile var saving = ""

    /** newest first */
    @Synchronized
    fun all(c: Context): List<Entry> = ArrayList(load(c))

    private fun load(c: Context): ArrayList<Entry> {
        entries?.let { return it }
        val list = ArrayList<Entry>()
        try {
            if (file(c).exists()) file(c).forEachLine { line ->
                try {
                    val o = JSONObject(line)
                    // only a plain file name of ours is ever opened or deleted
                    val audio = o.optString("a").takeUnless { '/' in it || '\\' in it } ?: ""
                    list.add(Entry(o.getLong("t"), o.optString("l"), o.getString("x"), o.optBoolean("s"), audio))
                } catch (e: JSONException) {
                    Log.w("Dictagram", "history line: $e")
                }
            }
        } catch (e: IOException) {
            Log.w("Dictagram", "history: $e")
        }
        entries = list
        return list
    }

    /** [text] may be empty when only the recording [audio] is left, to be written out again. */
    @Synchronized
    fun add(c: Context, text: String, language: String, audio: String = "") {
        if (!on(c) || (text.isBlank() && audio.isEmpty())) {
            discard(c, audio)
            return
        }
        val list = load(c)
        list.add(0, Entry(System.currentTimeMillis(), language, text.trim(), false, audio))
        trimHistory(list, MOST, keepAudio(c)).forEach { discard(c, it) }
        save(c)
    }

    @Synchronized
    fun discard(c: Context, audio: String) {
        if (audio.isNotEmpty()) File(recordings(c), audio).delete()
    }

    /** A new number of recordings to keep takes effect at once. */
    @Synchronized
    fun keepOnly(c: Context, recordings: Int) {
        Models.prefs(c).edit().putString("keepAudio", "$recordings").apply()
        trimHistory(load(c), MOST, recordings).forEach { discard(c, it) }
        save(c)
    }

    /** The words of a recording written out again. */
    @Synchronized
    fun rewrite(c: Context, entry: Entry, language: String, text: String) {
        if (entry !in load(c)) return
        entry.language = language
        entry.text = text
        save(c)
    }

    /** Recordings that belong to no entry, left by a killed app, are removed. */
    @Synchronized
    fun tidy(c: Context) {
        val known = load(c).mapTo(HashSet()) { it.audio }
        // one being recorded now has no entry yet: only old ones go
        val old = System.currentTimeMillis() - 3_600_000
        recordings(c).listFiles()?.forEach { if (it.name !in known && it.lastModified() < old) it.delete() }
    }

    @Synchronized
    fun star(c: Context, entry: Entry) {
        entry.star = !entry.star
        save(c)
    }

    @Synchronized
    fun delete(c: Context, entry: Entry) {
        load(c).remove(entry)
        discard(c, entry.audio)
        save(c)
    }

    @Synchronized
    fun clear(c: Context, keepStarred: Boolean) {
        val (stay, go) = load(c).partition { keepStarred && it.star }
        go.forEach { discard(c, it.audio) }
        entries = ArrayList(stay)
        save(c)
    }

    private fun save(c: Context) {
        val lines = load(c).joinToString("") {
            JSONObject().put("t", it.time).put("l", it.language).put("x", it.text).put("s", it.star)
                .put("a", it.audio).toString() + "\n"
        }
        try {
            val part = File(c.filesDir, "history.tmp")
            part.writeText(lines)
            if (!part.renameTo(file(c))) throw IOException("could not save")
        } catch (e: IOException) {
            Log.w("Dictagram", "history: $e")
        }
    }
}

/** "My words", the same as words.txt on Windows: a name to favour, or "heard = written", one a line. */
object Words {
    private fun file(c: Context) = File(c.filesDir, "words.txt")

    fun read(c: Context): String = try {
        if (file(c).exists()) file(c).readText() else ""
    } catch (e: IOException) {
        Log.w("Dictagram", "words: $e")
        ""
    }

    fun write(c: Context, text: String): Boolean = try {
        file(c).writeText(text)
        true
    } catch (e: IOException) {
        Log.w("Dictagram", "words: $e")
        false
    }
}
