package io.github.evilenor.dictagram

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.media.AudioFormat
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.provider.OpenableColumns
import android.util.Log
import java.io.File
import java.io.IOException
import java.nio.ByteOrder
import java.util.concurrent.Executors

/** A sound or video file to text and subtitles, all on the phone. One file at a time. */
object Transcriber {
    const val IDLE = 0
    const val READY = 1
    const val WORKING = 2
    const val DONE = 3
    const val FAILED = 4

    @Volatile var state = IDLE
        private set
    @Volatile var name = ""
        private set
    @Volatile var percent = 0
        private set
    /** how far it is, or why it failed */
    @Volatile var note = ""
        private set
    /** the words so far, packed as Native.transcribe makes them */
    @Volatile var words = ""
        private set
    /** the lines as the person corrected them, packed as Native.cues makes them; "" while untouched */
    @Volatile var edited = ""
        private set
    /** the subtitle style those lines were cut in: they stand only while it is the one chosen */
    @Volatile private var editedStyle = ""
    @Volatile private var stopped = false
    private var source: Uri? = null
    /** the format waiting while the person chooses where to save it */
    @Volatile var saving = "srt"

    /** the language the file was heard in, "" while unknown */
    @Volatile private var language = ""
    /** the finished file's lines with a translation under each, see [retell]; "" while there is none */
    @Volatile private var told = ""
    /** the language [told] is in */
    @Volatile var toldInto = ""
        private set
    // what [told] was made from: a fixed line or another way of sounding makes it stale
    @Volatile private var toldOf = ""
    private var toldMask = 0
    @Volatile var translating = false
        private set
    /** percent of the sentences translated */
    @Volatile var translated = 0
        private set
    /** why a translation did not finish */
    @Volatile var trouble = ""
        private set

    val busy get() = state == WORKING || translating

    fun style(c: Context) = Models.prefs(c).getString("subStyle", "standard") ?: "standard"

    private fun forget() {
        words = ""
        edited = ""
        told = ""
        toldInto = ""
        trouble = ""
        language = ""
        percent = 0
        note = ""
    }

    /** False while another file is being worked on. */
    fun choose(c: Context, uri: Uri): Boolean {
        if (busy) return false
        drop(c)
        source = uri
        name = displayName(c, uri)
        forget()
        state = READY
        return true
    }

    fun clear(c: Context) {
        if (busy) return
        drop(c)
        source = null
        forget()
        state = IDLE
    }

    /** Lines fixed by hand: work that opening another file would throw away. */
    val fixed get() = state == DONE && edited.isNotEmpty()

    private fun kept(c: Context) = File(c.filesDir, "transcript")

    private fun drop(c: Context) {
        kept(c).delete()
    }

    /** Writes down what has been read, so closing the app loses nothing. */
    @Synchronized
    private fun keep(c: Context) {
        if (words.isEmpty()) return
        try {
            val next = File(c.filesDir, "transcript.next")
            next.outputStream().buffered().use {
                Kept(state == WORKING, name, note, language, words, edited, editedStyle, told, toldInto, toldOf, toldMask)
                    .write(it)
            }
            if (!next.renameTo(kept(c))) throw IOException("could not be saved")
        } catch (e: IOException) {
            Log.w("Dictagram", "keep the transcript: $e")
        }
    }

    /** Brings the last file's words back after the app was closed. */
    fun restore(c: Context) {
        if (state != IDLE) return
        val file = kept(c)
        if (!file.isFile) return
        val last = try {
            file.inputStream().buffered().use { Kept.read(it) }
        } catch (e: IOException) {
            null
        } ?: return
        name = last.name
        note = if (last.working) Tongue.format("Dictagram was closed at %s. What was read is here.", last.note) else last.note
        language = last.language
        words = last.words
        edited = last.edited
        editedStyle = last.editedStyle
        told = last.told
        toldInto = last.toldInto
        toldOf = last.toldOf
        toldMask = last.toldMask
        percent = 100
        state = DONE
    }

    fun start(c: Context) {
        val uri = source ?: return
        if (busy) return
        forget()
        state = WORKING
        note = Tongue.tr("Reading the file\u2026")
        stopped = false
        val service = Intent(c, TranscribeService::class.java)
        // the right to read a shared file lasts as long as the service does; the service reads it from here
        if (uri.scheme == "content") service.setData(uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        if (!launch(c, service)) fail(Tongue.tr("Android did not let it start. Choose the file again."))
    }

    private fun launch(c: Context, service: Intent): Boolean = try {
        if (Build.VERSION.SDK_INT >= 26) c.startForegroundService(service) else c.startService(service)
        true
    } catch (e: RuntimeException) {
        Log.w("Dictagram", "transcribe: $e", e)
        false
    }

    fun stop() {
        stopped = true
    }

    /** the language chosen on the page to translate the file into, "" for none */
    fun into(c: Context) = Models.prefs(c).getString("fileInto", "") ?: ""

    /** The translation in use: chosen on the page, made, and still true of the lines and of how to sound. */
    private fun shown(c: Context): String? {
        val into = into(c)
        if (told.isEmpty() || into != toldInto || toldMask != Translation.mask(c, into)) return null
        return told.takeIf { toldOf == packed(c) }
    }

    fun isTranslated(c: Context) = shown(c) != null

    /** The languages of the file's sentences that a translation into [into] is made from. */
    fun spokenBesides(c: Context, into: String): List<String> {
        val lines = unpackLines(packed(c))
        return sentences(lines).map { r -> Languages.guess(joined(lines.slice(r).map { it.text }), language) }
            .filter { it != into && it in Translation.languages }.distinct()
    }

    fun translate(c: Context) {
        if (state != DONE || translating || into(c).isEmpty()) return
        translating = true
        translated = 0
        trouble = ""
        stopped = false
        if (!launch(c, Intent(c, TranscribeService::class.java).setAction(TranscribeService.TRANSLATE))) {
            translating = false
            trouble = Tongue.tr("Android did not let it start. Try again.")
        }
    }

    private fun own(c: Context, format: String) =
        if (corrected(c)) Native.renderCues(edited, format) else Native.subtitles(words, format, style(c))

    /** The whole file in one of the formats "srt", "vtt", "txt", "lrc" or "json", translated if that is shown. */
    fun render(c: Context, format: String): String {
        val lines = shown(c) ?: return own(c, format)
        if (!Models.prefs(c).getBoolean("fileBoth", false)) return Native.renderCues(saidOnly(lines), format)
        // as plain text, the whole of one and then the whole of the other reads best
        return if (format == "txt") own(c, "txt").trimEnd() + "\n\n" + Native.renderCues(saidOnly(lines), "txt")
        else Native.renderCues(lines, format)
    }

    /** the words for the card on the page: the translation alone when one is shown */
    fun preview(c: Context) = shown(c)?.let { Native.renderCues(saidOnly(it), "txt") } ?: own(c, "txt")

    /** Lines cut another way are other lines; going back to the style brings the corrections back. */
    fun corrected(c: Context) = edited.isNotEmpty() && editedStyle == style(c)

    private fun packed(c: Context) = if (corrected(c)) edited else Native.cues(words, style(c))

    /** The subtitle lines: when each starts, in seconds, and what it says. */
    fun lines(c: Context): List<Pair<Float, String>> = packed(c).split('\u001f').mapNotNull {
        val field = it.split('\u001e', limit = 3)
        if (field.size < 3) null else field[0].toFloat() to field[2]
    }

    fun correct(c: Context, at: Int, text: String) {
        edited = correctCue(packed(c), at, text)
        editedStyle = style(c)
        keep(c)
    }

    fun write(c: Context, uri: Uri) {
        note = try {
            val out = c.contentResolver.openOutputStream(uri) ?: throw IOException("no access")
            out.use { it.write(render(c, saving).toByteArray()) }
            Tongue.format("Saved %s", displayName(c, uri))
        } catch (e: Exception) {
            Log.w("Dictagram", "save: $e", e)
            Tongue.format("Not saved: %s", e.message.orEmpty())
        }
    }

    private fun displayName(c: Context, uri: Uri): String = try {
        c.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
            if (it.moveToFirst()) it.getString(0) else null
        } ?: uri.lastPathSegment ?: "file"
    } catch (e: RuntimeException) {
        uri.lastPathSegment ?: "file"
    }

    private fun fail(why: String) {
        note = why
        state = FAILED
    }

    /** A file that failed or was stopped halfway keeps what was read of it. */
    private fun partly(why: String) {
        if (words.isEmpty()) return fail(why)
        note = Tongue.format("%s. What was read is here.", why)
        state = DONE
    }

    private fun time(seconds: Double): String {
        val s = seconds.toLong()
        return if (s >= 3600) "%d:%02d:%02d".format(s / 3600, s / 60 % 60, s % 60) else "%d:%02d".format(s / 60, s % 60)
    }

    /** Runs on the service's thread; [moved] is told after each piece. */
    fun work(c: Context, moved: () -> Unit) {
        val uri = source ?: return
        var speech = 0L
        var lang = ""
        val all = StringBuilder()
        var length = 0.0
        var reached = 0.0
        val started = System.nanoTime()
        try {
            if (!Models.ready(c)) return fail(Tongue.tr("Download a language first"))
            speech = Native.open(Models.dir(c).path)
            val prefs = Models.prefs(c)
            // a file is written as it was said: commands belong to dictation
            Native.configure(speech, Words.read(c), prefs.getBoolean("paragraphs", true), prefs.getBoolean("mixed", true), prefs.getString("speed", "auto") == "fast", true,
                Commands.mine(c).joinToString(","), "", false, false)
            val forced = prefs.getString("fileLanguage", "") ?: ""
            read(c, uri) { pcm, n, rate, from, total ->
                // dictation comes first
                while (Voice.listening && !stopped) Thread.sleep(200)
                if (!stopped) {
                    length = total
                    val answer = Native.transcribe(speech, pcm, n, rate, forced, lang)
                    lang = add(all, answer, from)
                    language = lang
                    words = all.toString()
                    val done = from + n.toDouble() / rate
                    reached = done
                    percent = if (total > 0) (done * 100 / total).toInt().coerceIn(0, 100) else 0
                    note = if (total > 0) Tongue.format("%s of %s", time(done), time(total)) else time(done)
                    keep(c)
                    moved()
                }
                !stopped
            }
            if (stopped) {
                if (words.isNotEmpty()) partly(Tongue.format("Stopped at %s", time(reached)))
                else {
                    note = Tongue.tr("Stopped")
                    state = READY
                }
            } else if (words.isEmpty()) {
                fail(Tongue.tr("No speech was found in this file"))
            } else {
                percent = 100
                note = ""
                state = DONE
                // numbers only: what was said is never written to the log
                Log.i("Dictagram", "transcribed ${all.count { it == '\u001f' } + 1} words, ${length.toInt()} s of sound in " +
                    "${(System.nanoTime() - started) / 1_000_000} ms")
            }
        } catch (e: InterruptedException) {
            state = READY
        } catch (e: Exception) {
            Log.w("Dictagram", "transcribe: $e", e)
            partly(Tongue.format("This file could not be read on this phone (%s)", e.message ?: e.javaClass.simpleName))
        } catch (e: OutOfMemoryError) {
            partly(Tongue.tr("This phone ran out of memory for this file"))
        } finally {
            if (speech != 0L) Native.close(speech)
            if (state == DONE) keep(c)
        }
    }

    /** Runs on the service's thread: sentence by sentence, each line keeping its time. */
    fun retellFile(c: Context, moved: () -> Unit) {
        val into = into(c)
        val source = packed(c)
        val mask = Translation.mask(c, into)
        val beam = Translation.beam(c)
        val open = HashMap<String, Long>()
        val started = System.nanoTime()
        try {
            val lines = unpackLines(source)
            val groups = sentences(lines)
            val out = ArrayList<Line>()
            for ((n, group) in groups.withIndex()) {
                // dictation comes first
                while (Voice.listening && !stopped) Thread.sleep(200)
                if (stopped) return
                val part = lines.slice(group)
                val text = joined(part.map { it.text })
                val from = Languages.guess(text, language)
                if (from == into || from !in Translation.languages) out.addAll(part)
                else {
                    if (!Translation.ready(c, from, into)) {
                        throw IOException(Tongue.format("%s is not downloaded", Models.name(from)))
                    }
                    val handle = open.getOrPut(from) {
                        Native.translatorOpen(Translation.dir(c).path, from, into, Translation.threads())
                    }
                    out.addAll(retell(part, Native.translate(handle, text, beam, mask)))
                }
                translated = (n + 1) * 100 / groups.size
                moved()
            }
            told = packLines(out)
            toldOf = source
            toldInto = into
            toldMask = mask
            keep(c)
            // numbers only: what was said is never written to the log
            Log.i("Dictagram", "translated ${lines.size} lines in ${(System.nanoTime() - started) / 1_000_000} ms")
        } catch (e: Exception) {
            Log.w("Dictagram", "translate file: $e", e)
            trouble = Tongue.format("The translation stopped: %s", e.message ?: e.javaClass.simpleName)
        } catch (e: OutOfMemoryError) {
            trouble = Tongue.tr("This phone ran out of memory for the translation")
        } finally {
            open.values.forEach { Native.translatorClose(it) }
            translating = false
        }
    }

    /**
     * Decodes the file's first sound track with Android's own codecs and hands it over in pieces of
     * about a minute, mono at the file's rate, cut where it is quiet. [piece] gets the samples, how
     * many, their rate, where the piece starts and how long the file is (seconds), and answers
     * whether to go on.
     */
    private fun read(c: Context, uri: Uri, piece: (ShortArray, Int, Int, Double, Double) -> Boolean) {
        val extractor = MediaExtractor()
        var codec: MediaCodec? = null
        try {
            extractor.setDataSource(c, uri, null)
            var format: MediaFormat? = null
            var mime = ""
            for (i in 0 until extractor.trackCount) {
                val f = extractor.getTrackFormat(i)
                val m = f.getString(MediaFormat.KEY_MIME) ?: continue
                if (m.startsWith("audio/")) {
                    extractor.selectTrack(i)
                    format = f
                    mime = m
                    break
                }
            }
            val track = format ?: throw IOException("it has no sound")
            val total = if (track.containsKey(MediaFormat.KEY_DURATION)) track.getLong(MediaFormat.KEY_DURATION) / 1e6 else 0.0
            var rate = track.getInteger(MediaFormat.KEY_SAMPLE_RATE)
            var channels = track.getInteger(MediaFormat.KEY_CHANNEL_COUNT)
            var floats = false
            val decoder = MediaCodec.createDecoderByType(mime)
            codec = decoder
            decoder.configure(track, null, null, 0)
            decoder.start()

            var held = ShortArray(rate * 70)
            var n = 0
            var from = 0.0
            var raw = ShortArray(8192)
            var go = true
            fun send(count: Int) {
                if (count <= 0 || !go) return
                go = piece(held, count, rate, from, total)
                from += count.toDouble() / rate
                held.copyInto(held, 0, count, n)
                n -= count
            }
            val info = MediaCodec.BufferInfo()
            var fed = false
            var idle = 0
            while (go && !stopped) {
                if (!fed) {
                    val i = decoder.dequeueInputBuffer(10_000)
                    if (i >= 0) {
                        val size = extractor.readSampleData(decoder.getInputBuffer(i)!!, 0)
                        if (size < 0) {
                            decoder.queueInputBuffer(i, 0, 0, 0, MediaCodec.BUFFER_FLAG_END_OF_STREAM)
                            fed = true
                        } else {
                            decoder.queueInputBuffer(i, 0, size, extractor.sampleTime, 0)
                            extractor.advance()
                        }
                    }
                }
                val o = decoder.dequeueOutputBuffer(info, 10_000)
                if (o == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                    val now = decoder.outputFormat
                    send(n) // what was heard before the change keeps its rate
                    rate = now.getInteger(MediaFormat.KEY_SAMPLE_RATE)
                    channels = now.getInteger(MediaFormat.KEY_CHANNEL_COUNT)
                    floats = Build.VERSION.SDK_INT >= 24 && now.containsKey(MediaFormat.KEY_PCM_ENCODING) &&
                        now.getInteger(MediaFormat.KEY_PCM_ENCODING) == AudioFormat.ENCODING_PCM_FLOAT
                    if (held.size < rate * 70) held = held.copyOf(rate * 70)
                } else if (o >= 0) {
                    idle = 0
                    val out = decoder.getOutputBuffer(o)!!
                    out.position(info.offset)
                    out.limit(info.offset + info.size)
                    out.order(ByteOrder.nativeOrder())
                    val count: Int
                    if (floats) {
                        val from32 = out.asFloatBuffer()
                        count = from32.remaining()
                        if (raw.size < count) raw = ShortArray(count)
                        for (i in 0 until count) raw[i] = (from32.get().coerceIn(-1f, 1f) * 32767f).toInt().toShort()
                    } else {
                        val from16 = out.asShortBuffer()
                        count = from16.remaining()
                        if (raw.size < count) raw = ShortArray(count)
                        from16.get(raw, 0, count)
                    }
                    decoder.releaseOutputBuffer(o, false)
                    val each = channels.coerceAtLeast(1)
                    val frames = count / each
                    if (held.size < n + frames) held = held.copyOf(n + frames + rate)
                    for (f in 0 until frames) {
                        var sum = 0
                        for (ch in 0 until each) sum += raw[f * each + ch]
                        held[n++] = (sum / each).toShort()
                    }
                    if (n >= rate * 60) send(quiet(held, n, rate))
                    if (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) break
                } else if (fed && ++idle > 500) {
                    break // a damaged file: the decoder never says it has finished
                }
            }
            if (!stopped) send(n)
        } finally {
            try {
                codec?.stop()
            } catch (e: IllegalStateException) {
                Log.w("Dictagram", "codec: $e")
            }
            codec?.release()
            extractor.release()
        }
    }

    /** Adds one piece's answer to the words of the whole, moved by [from] seconds; answers its language. */
    internal fun add(all: StringBuilder, answer: String, from: Double): String {
        for (record in answer.substringAfter('\u001f').split('\u001f')) {
            val field = record.split('\u001e', limit = 4)
            if (field.size < 4) continue
            if (all.isNotEmpty()) all.append('\u001f')
            all.append(field[0].toFloat() + from.toFloat()).append('\u001e')
                .append(field[1].toFloat() + from.toFloat()).append('\u001e')
                .append(field[2]).append('\u001e').append(field[3])
        }
        return answer.substringBefore('\u001f')
    }

    /** The quietest tenth of a second in the last fifteen: a good place to cut. */
    internal fun quiet(pcm: ShortArray, n: Int, rate: Int): Int {
        val step = rate / 10
        var best = n
        var least = Long.MAX_VALUE
        var at = maxOf(step, n - rate * 15)
        while (at + step <= n) {
            var power = 0L
            for (i in at until at + step) power += pcm[i].toLong() * pcm[i]
            if (power < least) {
                least = power
                best = at + step / 2
            }
            at += step
        }
        return best
    }
}

/** Keeps the app alive, with a note in the shade, while a file is being transcribed or translated. */
class TranscribeService : Service() {
    // one job at a time: a translation asked for while the transcription is still closing down waits its turn
    private val worker = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())
    private var jobs = 0 // main thread only

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == STOP) {
            Transcriber.stop()
            if (jobs == 0) stopSelf()
            return START_NOT_STICKY
        }
        startForeground(NOTE, note())
        jobs++
        val translation = intent?.action == TRANSLATE
        val lock = (getSystemService(Context.POWER_SERVICE) as PowerManager)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "dictagram:transcribe")
        lock.acquire(6 * 60 * 60 * 1000L) // the screen may go off; the work goes on
        val notes = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        worker.execute {
            try {
                val moved = { notes.notify(NOTE, note()) }
                if (translation) Transcriber.retellFile(applicationContext, moved)
                else Transcriber.work(applicationContext, moved)
            } finally {
                if (lock.isHeld) lock.release()
                main.post {
                    if (--jobs == 0) {
                        @Suppress("DEPRECATION")
                        stopForeground(true)
                        stopSelf()
                    }
                }
            }
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        worker.shutdown()
        super.onDestroy()
    }

    // Android 15 gives such a service six hours a day: what was read is kept, and not stopping would be a crash
    override fun onTimeout(startId: Int, fgsType: Int) {
        Transcriber.stop()
        stopSelf()
    }

    private fun note(): Notification {
        val builder = if (Build.VERSION.SDK_INT >= 26) {
            val notes = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            notes.createNotificationChannel(NotificationChannel("files", Tongue.tr("Transcribing"),
                NotificationManager.IMPORTANCE_LOW))
            Notification.Builder(this, "files")
        } else {
            @Suppress("DEPRECATION") Notification.Builder(this)
        }
        var fixed = PendingIntent.FLAG_UPDATE_CURRENT
        if (Build.VERSION.SDK_INT >= 23) fixed = fixed or PendingIntent.FLAG_IMMUTABLE
        val open = Intent(this, SettingsActivity::class.java).putExtra("page", "transcribe")
        val halt = Intent(this, TranscribeService::class.java).setAction(STOP)
        val translation = Transcriber.translating
        val percent = if (translation) Transcriber.translated else Transcriber.percent
        @Suppress("DEPRECATION")
        builder.setSmallIcon(android.R.drawable.ic_btn_speak_now)
            .setContentTitle(Tongue.format(if (translation) "Translating %s" else "Transcribing %s", Transcriber.name))
            .setContentText(if (translation) Tongue.format("%d%%", percent) else Transcriber.note)
            .setProgress(100, percent, percent == 0)
            .setContentIntent(PendingIntent.getActivity(this, 2, open, fixed))
            .addAction(android.R.drawable.ic_media_pause, Tongue.tr("Stop"),
                PendingIntent.getService(this, 3, halt, fixed))
            .setOngoing(true)
            .setOnlyAlertOnce(true)
        return builder.build()
    }

    companion object {
        const val TRANSLATE = "translate"
        private const val NOTE = 2
        private const val STOP = "stop"
    }
}

/**
 * [packed] with the words of line [at] replaced; a line left empty is taken out, but never the last one.
 * No Android code, so CI can unit test it.
 */
internal fun correctCue(packed: String, at: Int, text: String): String {
    val rows = packed.split('\u001f').toMutableList()
    val field = rows.getOrNull(at)?.split('\u001e', limit = 3) ?: return packed
    if (field.size < 3) return packed
    val said = text.replace(Regex("[\\s\u001e\u001f]+"), " ").trim()
    if (said.isNotEmpty()) rows[at] = "${field[0]}\u001e${field[1]}\u001e$said"
    else if (rows.size > 1) rows.removeAt(at)
    return rows.joinToString("\u001f")
}
