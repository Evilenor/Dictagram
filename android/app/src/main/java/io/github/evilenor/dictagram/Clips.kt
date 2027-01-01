package io.github.evilenor.dictagram

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log
import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.util.concurrent.Executors

/**
 * One copied text, or with [pic] one copied picture, [text] being the name of our copy of it.
 * [cut] is the shortcut a pinned text is offered for when it is typed.
 */
data class Clip(val text: String, val time: Long, val pinned: Boolean = false, val pic: Boolean = false,
    val cut: String = "")

/** The rules of the clipboard history. No Android code, so CI can unit test them. */
object ClipRules {
    /** unpinned ones beyond this many go, the oldest first; pinned ones have no limit */
    const val MOST = 30
    /** a longer text is not kept: a cut one would paste wrong */
    const val LONGEST = 20_000
    /** a shortcut is one short word */
    const val CUT = 32

    fun keeps(text: String) = text.isNotBlank() && text.length <= LONGEST

    /** pinned ones first, the newest first in each part */
    fun sort(list: List<Clip>): List<Clip> {
        val (pinned, loose) = list.sortedByDescending { it.time }.partition { it.pinned }
        return pinned + loose.take(MOST)
    }

    /** A copy made again moves up; a pinned one stays where it was put. */
    fun add(list: List<Clip>, text: String, now: Long, pic: Boolean = false): List<Clip> {
        if (!keeps(text)) return list
        if (list.any { it.text == text && it.pinned }) return sort(list)
        return sort(list.filter { it.text != text } + Clip(text, now, false, pic))
    }

    /** Pins or unpins; the time starts again, so an unpinned one does not expire at once. */
    fun pin(list: List<Clip>, text: String, now: Long) =
        sort(list.map { if (it.text == text) it.copy(time = now, pinned = !it.pinned, cut = "") else it })

    /** A shortcut as it is stored: no spaces, not too long. */
    fun cut(typed: String) = typed.filterNot { it.isWhitespace() }.take(CUT)

    /** Another pinned copy answers to this shortcut already. */
    fun taken(list: List<Clip>, text: String, cut: String): Boolean {
        val short = cut(cut)
        return short.isNotEmpty() && list.any { it.text != text && it.cut.equals(short, ignoreCase = true) }
    }

    /** Pins [text] for good, with its shortcut unless that one is taken. A pinned one keeps its place. */
    fun keep(list: List<Clip>, text: String, cut: String, now: Long): List<Clip> {
        if (!keeps(text)) return list
        val old = list.firstOrNull { it.text == text }
        val short = if (taken(list, text, cut)) "" else cut(cut)
        val kept = Clip(text, if (old?.pinned == true) old.time else now, true, old?.pic == true, short)
        return sort(list.filter { it.text != text } + kept)
    }

    /** Moves a pinned copy [by] places among the pinned ones: -1 is up. */
    fun move(list: List<Clip>, text: String, by: Int): List<Clip> {
        val (pinned, loose) = sort(list).partition { it.pinned }
        val from = pinned.indexOfFirst { it.text == text }
        val to = from + by
        if (from < 0 || to !in pinned.indices) return list
        val order = pinned.toMutableList().apply { add(to, removeAt(from)) }
        // the places keep their times, so the order holds after the list is read again
        return order.mapIndexed { i, clip -> clip.copy(time = pinned[i].time) } + loose
    }

    /** The word just typed and the pinned text it is the shortcut of, or nothing. */
    fun meant(list: List<Clip>, before: CharSequence): Pair<String, Clip>? {
        var i = before.length
        while (i > 0 && !before[i - 1].isWhitespace()) i--
        val typed = before.substring(i)
        if (typed.isEmpty()) return null
        val clip = list.firstOrNull { it.pinned && !it.pic && it.cut.equals(typed, ignoreCase = true) }
        return clip?.let { typed to it }
    }

    /** [keep] is in ms; 0 keeps everything until it is deleted. */
    fun prune(list: List<Clip>, now: Long, keep: Long) =
        if (keep <= 0) list else list.filter { it.pinned || now - it.time < keep }
}

/**
 * What was copied: texts and pictures, in the app's private storage.
 * A copy its app marks as secret, or one made in a password or private field, is never kept.
 */
object Clips {
    /** how long the newest copy is offered above the keys */
    private const val OFFERED = 60_000L
    /** ClipDescription.EXTRA_IS_SENSITIVE, set by password managers */
    private const val SECRET = "android.content.extra.IS_SENSITIVE"
    private var list: List<Clip>? = null
    private var fresh: Clip? = null
    /** the file is there but could not be read: saving now would lose the pinned copies */
    private var unread = false
    private val work = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())
    /** pictures on their way in: their files are there before the list names them */
    private var taking = 0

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

    private fun current(c: Context): ClipData? = try {
        (c.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).primaryClip
    } catch (e: SecurityException) {
        null
    }?.takeIf { it.itemCount > 0 }

    /**
     * Tells one copy from the next, so a deleted one does not come back. Only the time Android stamps on it
     * is kept, nothing made from what was copied: a password must leave no trace.
     */
    private fun seen(c: Context, data: ClipData) {
        if (Build.VERSION.SDK_INT >= 26) {
            Models.prefs(c).edit().putLong("clipSeen", data.description.timestamp).apply()
        }
    }

    /** Before Android 8 a copy carries no time, so none is taken after the fact. */
    private fun known(c: Context, data: ClipData) =
        Build.VERSION.SDK_INT < 26 || Models.prefs(c).getLong("clipSeen", -1) == data.description.timestamp

    /** A copy made in a private or password field: never taken, not even later. */
    fun skip(c: Context) {
        fresh = null
        current(c)?.let { seen(c, it) }
    }

    /**
     * Something is on the phone's clipboard: just copied, or with [late] found when the panel opens
     * (copied while another keyboard was in use). [done] runs once a picture is in.
     */
    fun copied(c: Context, late: Boolean = false, done: () -> Unit = {}) {
        if (!late) fresh = null
        if (!on(c)) return
        val data = current(c) ?: return
        if (Build.VERSION.SDK_INT >= 24 && data.description.extras?.getBoolean(SECRET) == true) return
        if (late && known(c, data)) return
        seen(c, data)
        val item = data.getItemAt(0)
        val text = item.text?.toString()
        if (text != null) {
            if (!ClipRules.keeps(text)) return
            val now = System.currentTimeMillis()
            save(c, ClipRules.add(all(c), text, now))
            if (!late) fresh = Clip(text, now)
            return
        }
        val uri = item.uri ?: return
        val app = c.applicationContext
        taking++
        work.execute {
            val name = Pics.keep(app, uri)
            main.post {
                taking--
                if (name != null) {
                    save(app, ClipRules.add(all(app), name, System.currentTimeMillis(), true))
                    done()
                }
            }
        }
    }

    /** Pictures no copy names any more. Only when nothing can be taken back. */
    fun tidy(c: Context) {
        val kept = all(c).filter { it.pic }.map { it.text }.toSet()
        if (unread || taking > 0) return
        Pics.dir(c).listFiles()?.forEach { if (it.name !in kept && !it.name.endsWith(".part")) it.delete() }
    }

    /** The copy to offer above the keys, or nothing. */
    fun offered(): String = fresh?.takeIf { System.currentTimeMillis() - it.time < OFFERED }?.text.orEmpty()

    /** It was pasted, or the person went on typing. */
    fun used() {
        fresh = null
    }

    fun pin(c: Context, clip: Clip) = save(c, ClipRules.pin(all(c), clip.text, System.currentTimeMillis()))

    fun keepAs(c: Context, text: String, cut: String) =
        save(c, ClipRules.keep(all(c), text, cut, System.currentTimeMillis()))

    fun move(c: Context, clip: Clip, by: Int) = save(c, ClipRules.move(all(c), clip.text, by))

    /** Pinned copies never expire, so the list is not pruned on every key. */
    fun meant(c: Context, before: CharSequence) = ClipRules.meant(load(c), before)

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
        tidy(c)
    }

    private fun load(c: Context): List<Clip> {
        list?.let { return it }
        val read = ArrayList<Clip>()
        unread = false
        try {
            if (file(c).exists()) file(c).forEachLine { line ->
                try {
                    val o = JSONObject(line)
                    read.add(Clip(o.getString("x"), o.getLong("t"), o.optBoolean("p"), o.optBoolean("i"),
                        o.optString("s", "")))
                } catch (e: JSONException) {
                    // the line itself is not logged: it is something the person copied
                    Log.w("Dictagram", "clipboard history: a line could not be read")
                }
            }
        } catch (e: IOException) {
            Log.w("Dictagram", "clipboard history: $e")
            unread = true
        }
        return ClipRules.sort(read).also { if (!unread) list = it }
    }

    private fun save(c: Context, clips: List<Clip>) {
        if (unread) return
        list = clips
        val lines = clips.joinToString("") {
            val o = JSONObject().put("t", it.time).put("x", it.text).put("p", it.pinned).put("i", it.pic)
            if (it.cut.isNotEmpty()) o.put("s", it.cut)
            o.toString() + "\n"
        }
        try {
            val part = File(c.filesDir, "clips.tmp")
            FileOutputStream(part).use {
                it.write(lines.toByteArray())
                // on the disk before it replaces the old file, or a flat battery takes the pins
                it.fd.sync()
            }
            if (!part.renameTo(file(c))) throw IOException("could not save")
        } catch (e: IOException) {
            Log.w("Dictagram", "clipboard history: $e")
        }
    }
}
