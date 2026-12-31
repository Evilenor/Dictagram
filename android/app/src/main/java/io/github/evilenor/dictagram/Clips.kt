package io.github.evilenor.dictagram

import android.content.ClipboardManager
import android.content.Context
import android.os.Build
import android.util.Log
import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.io.IOException

/** One copied text. */
data class Clip(val text: String, val time: Long, val pinned: Boolean = false)

/** The rules of the clipboard history. No Android code, so CI can unit test them. */
object ClipRules {
    /** unpinned ones beyond this many go, the oldest first */
    const val MOST = 30
    /** a longer text is not kept: a cut one would paste wrong */
    const val LONGEST = 20_000

    fun keeps(text: String) = text.isNotBlank() && text.length <= LONGEST

    /** pinned ones first, the newest first in each part */
    fun sort(list: List<Clip>): List<Clip> {
        val (pinned, loose) = list.sortedByDescending { it.time }.partition { it.pinned }
        return pinned + loose.take(MOST)
    }

    /** A text copied again moves up and stays pinned if it was. */
    fun add(list: List<Clip>, text: String, now: Long): List<Clip> {
        if (!keeps(text)) return list
        val pinned = list.any { it.text == text && it.pinned }
        return sort(list.filter { it.text != text } + Clip(text, now, pinned))
    }

    /** Pins or unpins; the time starts again, so an unpinned one does not expire at once. */
    fun pin(list: List<Clip>, text: String, now: Long) =
        sort(list.map { if (it.text == text) Clip(text, now, !it.pinned) else it })

    /** [keep] is in ms; 0 keeps everything until it is deleted. */
    fun prune(list: List<Clip>, now: Long, keep: Long) =
        if (keep <= 0) list else list.filter { it.pinned || now - it.time < keep }
}

/**
 * What was copied, as long as this keyboard is the phone's keyboard: text only, in the app's private storage.
 * A copy its app marks as secret, or one made in a password or private field, is never kept.
 */
object Clips {
    /** how long the newest copy is offered above the keys */
    private const val OFFERED = 60_000L
    /** ClipDescription.EXTRA_IS_SENSITIVE, set by password managers */
    private const val SECRET = "android.content.extra.IS_SENSITIVE"
    private var list: List<Clip>? = null
    private var fresh: Clip? = null

    private fun file(c: Context) = File(c.filesDir, "clips.jsonl")

    fun on(c: Context) = Models.prefs(c).getBoolean("clipboard", true)

    private fun keep(c: Context) =
        (Models.prefs(c).getString("clipKeep", "1")?.toLongOrNull() ?: 1L) * 3_600_000L

    /** pinned ones first, then the newest; the expired ones leave the disk here */
    fun all(c: Context): List<Clip> {
        val stored = load(c)
        val left = ClipRules.prune(stored, System.currentTimeMillis(), keep(c))
        if (left.size != stored.size) save(c, left)
        return left
    }

    /** Something was just copied. */
    fun copied(c: Context) {
        fresh = null
        if (!on(c)) return
        val data = try {
            (c.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).primaryClip
        } catch (e: SecurityException) {
            null
        } ?: return
        if (data.itemCount == 0) return
        if (Build.VERSION.SDK_INT >= 24 && data.description.extras?.getBoolean(SECRET) == true) return
        // plain text only: turning a picture or a file into text would read it
        val text = data.getItemAt(0).text?.toString() ?: return
        if (!ClipRules.keeps(text)) return
        val now = System.currentTimeMillis()
        save(c, ClipRules.add(all(c), text, now))
        fresh = Clip(text, now)
    }

    /** The copy to offer above the keys, or nothing. */
    fun offered(): String = fresh?.takeIf { System.currentTimeMillis() - it.time < OFFERED }?.text.orEmpty()

    /** It was pasted, or the person went on typing. */
    fun used() {
        fresh = null
    }

    fun pin(c: Context, clip: Clip) = save(c, ClipRules.pin(all(c), clip.text, System.currentTimeMillis()))

    fun delete(c: Context, clip: Clip) {
        if (fresh?.text == clip.text) fresh = null
        save(c, all(c).filter { it.text != clip.text })
    }

    fun restore(c: Context, clip: Clip) =
        save(c, ClipRules.sort(all(c).filter { it.text != clip.text } + clip))

    /** Everything that is not pinned, or with [pinned] everything. */
    fun clear(c: Context, pinned: Boolean = false) {
        fresh = null
        save(c, if (pinned) emptyList() else all(c).filter { it.pinned })
    }

    private fun load(c: Context): List<Clip> {
        list?.let { return it }
        val read = ArrayList<Clip>()
        try {
            if (file(c).exists()) file(c).forEachLine { line ->
                try {
                    val o = JSONObject(line)
                    read.add(Clip(o.getString("x"), o.getLong("t"), o.optBoolean("p")))
                } catch (e: JSONException) {
                    // the line itself is not logged: it is something the person copied
                    Log.w("Dictagram", "clipboard history: a line could not be read")
                }
            }
        } catch (e: IOException) {
            Log.w("Dictagram", "clipboard history: $e")
        }
        return ClipRules.sort(read).also { list = it }
    }

    private fun save(c: Context, clips: List<Clip>) {
        list = clips
        val lines = clips.joinToString("") {
            JSONObject().put("t", it.time).put("x", it.text).put("p", it.pinned).toString() + "\n"
        }
        try {
            val part = File(c.filesDir, "clips.tmp")
            part.writeText(lines)
            if (!part.renameTo(file(c))) throw IOException("could not save")
        } catch (e: IOException) {
            Log.w("Dictagram", "clipboard history: $e")
        }
    }
}
