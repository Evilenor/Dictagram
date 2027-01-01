package io.github.evilenor.dictagram

import android.content.Context
import android.util.Log
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.Locale
import java.util.concurrent.ConcurrentHashMap
import java.util.zip.GZIPInputStream

/** Speech models: fetched over HTTPS from the recognizer's publishers, checked, kept in private storage. */
object Models {
    private val SOURCES = listOf(
        "https://raw.githubusercontent.com/dkaraush/tinyasr/39021c5372df3d311c9968583c60331e03ab097b/models/",
        "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/",
    )
    private val FIRST = listOf("fa.tzf", "en-fa.tzf", "en-ru-uk.tzf", "tr-az.tzf")
    private val base = PACKS.filter { !it.name.endsWith(".tzf") }
    val languagePacks = PACKS.filter { it.name.endsWith(".tzf") }
        .sortedBy { p -> FIRST.indexOf(p.name).let { if (it < 0) FIRST.size else it } }

    /** pack name -> percent while downloading, -1 after a failure */
    val progress = ConcurrentHashMap<String, Int>()
    private val baseLock = Any()

    fun prefs(c: Context) = c.getSharedPreferences("settings", Context.MODE_PRIVATE)
    fun dir(c: Context) = File(c.filesDir, "models").apply { mkdirs() }
    fun has(c: Context, p: Pack) = File(dir(c), p.name).exists()
    fun delete(c: Context, p: Pack) { File(dir(c), p.name).delete() }
    /** bytes of [p] that an interrupted download left behind */
    fun kept(dir: File, p: Pack) = File(dir, p.name + ".gz.part").length()
    /** where an interrupted download of [p] stands, in percent; null when nothing of it is here */
    fun paused(c: Context, p: Pack): Int? =
        kept(dir(c), p).let { if (it > 0) (it * 100 / p.size).toInt().coerceAtMost(99) else null }
    fun ready(c: Context) = base.all { has(c, it) } && languagePacks.any { has(c, it) }
    private fun codes(p: Pack) = p.name.removeSuffix(".tzf").split('-')
    /** a language's name in the language the pages are in */
    fun name(code: String): String = if (code.isEmpty()) Tongue.tr("Detect automatically")
    else Locale(code).getDisplayLanguage(Locale(Tongue.code))
    /** whether what was typed into a search names the language, in the pages' words or in English */
    fun called(code: String, typed: String) = typed.isEmpty() || name(code).contains(typed, true) ||
        Locale(code).getDisplayLanguage(Locale.ENGLISH).contains(typed, true) ||
        Locale(code).getDisplayLanguage(Locale(code)).contains(typed, true)
    fun called(p: Pack, typed: String) = codes(p).any { called(it, typed) }
    fun label(p: Pack) = codes(p).joinToString(", ") { name(it) }
    /** what sets a pack apart from another with the same language, as measured for the choice in engine asr.rs */
    fun note(p: Pack) = when (p.name) {
        "fa.tzf" -> Tongue.tr("Best for Persian")
        "en-fa.tzf" -> Tongue.tr("Persian mixed with English")
        "en-ru-uk.tzf" -> Tongue.tr("Best for English")
        else -> ""
    }
    /** the languages whose speech packs are on the phone */
    fun installed(c: Context) = languagePacks.filter { has(c, it) }.flatMap { codes(it) }.distinct()

    /** Moves the speech language on: automatic, then each installed one. */
    fun nextLanguage(c: Context): String {
        val all = listOf("") + installed(c)
        val next = all[(all.indexOf(prefs(c).getString("speech", "") ?: "") + 1) % all.size]
        prefs(c).edit().putString("speech", next).apply()
        return next
    }

    fun download(c: Context, pack: Pack) {
        val old = progress.put(pack.name, 0)
        if (old != null && old >= 0) return
        val dir = dir(c.applicationContext)
        Thread {
            try {
                synchronized(baseLock) { base.filter { !File(dir, it.name).exists() }.forEach { fetch(dir, it) {} } }
                fetch(dir, pack) { progress[pack.name] = it }
                progress.remove(pack.name)
            } catch (e: Exception) {
                Log.w("Dictagram", "download ${pack.name}: $e", e)
                Stopped.note("model:${pack.name}", e, dir.usableSpace)
                progress[pack.name] = -1
            }
        }.start()
    }

    fun fetch(dir: File, p: Pack, sources: List<String> = SOURCES, report: (Int) -> Unit) {
        val part = File(dir, p.name + ".gz.part")
        var failure: Exception = IOException("no source")
        for (source in sources) {
            try {
                if (part.length() > p.size) part.delete()
                pull(URL(source + p.name + ".gz"), part, p.size, report)
                if (part.length() != p.size) throw IOException("incomplete")
                if (blobId(part) != p.sha) {
                    part.delete()
                    throw IOException("checksum mismatch")
                }
                val tmp = File(dir, p.name + ".tmp")
                try {
                    GZIPInputStream(part.inputStream()).use { from -> FileOutputStream(tmp).use { from.copyTo(it) } }
                    if (!tmp.renameTo(File(dir, p.name))) throw IOException("could not save")
                } finally {
                    tmp.delete() // already gone after the rename; on a full phone it would only take room
                }
                part.delete()
                return
            } catch (e: Exception) {
                failure = e
            }
        }
        throw failure
    }

    /** Continues a half-fetched file where it stopped. */
    internal fun pull(url: URL, part: File, size: Long, report: (Int) -> Unit) {
        var have = part.length()
        if (have >= size) return
        val link = url.openConnection() as HttpURLConnection
        link.connectTimeout = 20_000
        link.readTimeout = 30_000
        link.setRequestProperty("Accept-Encoding", "identity")
        if (have > 0) link.setRequestProperty("Range", "bytes=$have-")
        try {
            val code = link.responseCode
            if (code != 200 && code != 206) throw IOException("HTTP $code")
            if (code == 200) have = 0
            link.inputStream.use { from ->
                FileOutputStream(part, code == 206).use { to ->
                    val buffer = ByteArray(65536)
                    while (true) {
                        val n = from.read(buffer)
                        if (n < 0) break
                        have += n
                        if (have > size) throw IOException("larger than expected")
                        to.write(buffer, 0, n)
                        report((have * 100 / size).toInt())
                    }
                }
            }
        } finally {
            link.disconnect()
        }
    }

    /** the id git gives these bytes, which the publishers' repositories show */
    internal fun blobId(file: File): String {
        val digest = MessageDigest.getInstance("SHA-1")
        digest.update("blob ${file.length()}\u0000".toByteArray())
        file.inputStream().use { from ->
            val buffer = ByteArray(65536)
            while (true) {
                val n = from.read(buffer)
                if (n < 0) break
                digest.update(buffer, 0, n)
            }
        }
        return digest.digest().joinToString("") { "%02x".format(it) }
    }
}
