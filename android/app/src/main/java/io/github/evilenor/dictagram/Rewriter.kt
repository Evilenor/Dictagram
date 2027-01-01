package io.github.evilenor.dictagram

import android.content.Context
import android.util.Log
import java.io.File
import java.io.IOException
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** A kept recording written out again, with an engine of its own so that dictation never waits for it. */
object Rewriter {
    /** the recording being written out, "" when none */
    @Volatile var busy = ""
        private set
    /** why the last one failed, "" when it did not */
    @Volatile var error = ""
        private set
    /** counts the jobs that have ended, so that a page sees even one that failed at once */
    @Volatile var done = 0
        private set

    /** Main thread. One at a time. */
    fun start(c: Context, entry: Entry) {
        if (busy.isNotEmpty()) return
        val app = c.applicationContext
        val file = History.recording(app, entry) ?: return
        busy = entry.audio
        error = ""
        Thread { work(app, entry, file) }.start()
    }

    private fun work(c: Context, entry: Entry, file: File) {
        var speech = 0L
        val started = System.nanoTime()
        try {
            if (!Models.ready(c)) {
                error = Tongue.tr("Download a language first")
                return
            }
            speech = Native.open(Models.dir(c).path)
            val prefs = Models.prefs(c)
            Native.configure(speech, Words.read(c), prefs.getBoolean("paragraphs", true), prefs.getBoolean("mixed", true), prefs.getString("speed", "auto") == "fast", true,
            Commands.mine(c).joinToString(","), "", false, false)
            val forced = prefs.getString("speech", "") ?: ""
            val words = StringBuilder()
            var language = ""
            pieces(file) { pcm, n, from ->
                // between pieces too: a dictation started meanwhile goes first
                while (Voice.listening) Thread.sleep(200)
                language = Transcriber.add(words,
                    Native.transcribe(speech, pcm, n, Tape.RATE, forced, language), from)
            }
            val text = if (words.isEmpty()) "" else Native.tidy(Native.subtitles(words.toString(), "txt", "standard"),
                prefs.getBoolean("noPeriod", false), prefs.getBoolean("latinDigits", false), Commands.heard(c)).trim()
            if (text.isEmpty()) error = Tongue.tr("No words were heard in that recording")
            else {
                History.rewrite(c, entry, language, text)
                // numbers only: what was said is never written to the log
                Log.i("Dictagram", "written again: ${words.count { it == '\u001f' } + 1} words in " +
                    "${(System.nanoTime() - started) / 1_000_000} ms")
            }
        } catch (e: IOException) {
            Log.w("Dictagram", "again: $e")
            error = Tongue.tr("The recording could not be read")
        } catch (e: RuntimeException) {
            Log.w("Dictagram", "again: $e", e)
            error = e.message ?: Tongue.tr("Something went wrong")
        } catch (e: OutOfMemoryError) {
            error = Tongue.tr("This phone ran out of memory")
        } finally {
            if (speech != 0L) Native.close(speech)
            busy = ""
            done++
        }
    }

    /** The recording in pieces of up to a minute, cut where it is quiet. */
    private fun pieces(file: File, piece: (ShortArray, Int, Double) -> Unit) {
        RandomAccessFile(file, "r").use { from ->
            from.seek(Tape.HEADER.toLong())
            val held = ShortArray(Tape.RATE * 60)
            var n = 0
            var passed = 0
            while (true) {
                val want = minOf((held.size - n) * 2L, (from.length() - from.filePointer) and 1L.inv()).toInt()
                if (want > 0) {
                    val bytes = ByteArray(want)
                    from.readFully(bytes)
                    ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN).asShortBuffer().get(held, n, want / 2)
                    n += want / 2
                }
                if (n == 0) return
                val last = from.length() - from.filePointer < 2
                val cut = if (last) n else Transcriber.quiet(held, n, Tape.RATE)
                piece(held, cut, passed.toDouble() / Tape.RATE)
                passed += cut
                held.copyInto(held, 0, cut, n)
                n -= cut
            }
        }
    }
}
