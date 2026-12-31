package io.github.evilenor.dictagram

import android.content.Context
import android.util.Log
import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.io.IOException

/** One dictation as it was typed. */
class Entry(val time: Long, val language: String, val text: String, var star: Boolean)

/** What was dictated: text only, in the app's private storage, never from password or incognito fields. */
object History {
    private const val MOST = 500
    private var entries: ArrayList<Entry>? = null

    private fun file(c: Context) = File(c.filesDir, "history.jsonl")

    fun on(c: Context) = Models.prefs(c).getBoolean("history", true)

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
                    list.add(Entry(o.getLong("t"), o.optString("l"), o.getString("x"), o.optBoolean("s")))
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

    @Synchronized
    fun add(c: Context, text: String, language: String) {
        if (!on(c) || text.isBlank()) return
        val list = load(c)
        list.add(0, Entry(System.currentTimeMillis(), language, text.trim(), false))
        // the oldest go first; starred ones stay
        var extra = list.count { !it.star } - MOST
        var i = list.lastIndex
        while (extra > 0 && i >= 0) {
            if (!list[i].star) {
                list.removeAt(i)
                extra--
            }
            i--
        }
        save(c)
    }

    @Synchronized
    fun star(c: Context, entry: Entry) {
        entry.star = !entry.star
        save(c)
    }

    @Synchronized
    fun delete(c: Context, entry: Entry) {
        load(c).remove(entry)
        save(c)
    }

    @Synchronized
    fun clear(c: Context, keepStarred: Boolean) {
        load(c).removeAll { !keepStarred || !it.star }
        save(c)
    }

    private fun save(c: Context) {
        val lines = load(c).joinToString("") {
            JSONObject().put("t", it.time).put("l", it.language).put("x", it.text).put("s", it.star).toString() + "\n"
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
