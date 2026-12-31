package io.github.evilenor.dictagram

import android.annotation.SuppressLint
import android.content.Context
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioRecord
import android.media.MediaRecorder
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import java.util.Locale
import kotlin.math.sqrt

/** One dictation at a time: the microphone on one thread, the recognizer on another. Audio is never stored. */
class Voice(
    private val context: Context,
    /** the words on the panel changed */
    private val heard: () -> Unit,
    /** the dictation is over: the text, and the code of its language */
    private val typed: (String, String) -> Unit,
) {
    private val worker = HandlerThread("speech").apply { start() }
    private val engine = Handler(worker.looper)
    private val main = Handler(Looper.getMainLooper())
    private var speech = 0L // engine thread only

    @Volatile var state = ""
        private set
    @Volatile var message = ""
        private set
    @Volatile var level = 0f
        private set
    @Volatile var finishing = false
        private set
    @Volatile var paused = false
    /** the code of the language being spoken, "" while unsure */
    @Volatile var spoken = ""
        private set
    @Volatile private var turn = 0
    private var samples = 0 // speech thread only
    private var work = 0L // speech thread only: ms spent recognizing
    var born = 0L
        private set

    private val audio = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    private val focus = AudioManager.OnAudioFocusChangeListener { }

    companion object {
        /** the microphone is in use: a file being transcribed waits (dictation comes first) */
        @Volatile var listening = false
            private set
    }

    private fun prefs() = Models.prefs(context)

    private fun rest() {
        engine.removeCallbacks(unload)
        engine.postDelayed(unload, (prefs().getString("unload", "120")?.toLongOrNull() ?: 120L) * 1000)
    }

    /** other apps' music waits while the person speaks */
    @Suppress("DEPRECATION")
    private fun hush(on: Boolean) {
        if (!on) audio.abandonAudioFocus(focus)
        else if (prefs().getBoolean("muteOthers", true)) {
            audio.requestAudioFocus(focus, AudioManager.STREAM_MUSIC, AudioManager.AUDIOFOCUS_GAIN_TRANSIENT)
        }
    }

    private fun click(effect: Int) {
        if (prefs().getBoolean("sounds", true)) audio.playSoundEffect(effect, 0.6f)
    }

    // the models give their memory back once idle for as long as chosen
    private val unload = Runnable {
        if (speech != 0L) Native.close(speech)
        speech = 0L
    }

    private fun run(id: Int, work: () -> Unit) {
        engine.post {
            if (id == turn) try {
                work()
            } catch (e: RuntimeException) {
                Log.w("Dictagram", e)
                if (message.isEmpty()) message = e.message ?: "Something went wrong"
            }
        }
    }

    fun start() {
        val id = ++turn
        state = ""; message = ""; level = 0f; paused = false; finishing = false; spoken = ""
        born = SystemClock.uptimeMillis()
        engine.removeCallbacks(unload)
        listening = true
        click(AudioManager.FX_KEYPRESS_STANDARD)
        hush(true)
        run(id) {
            samples = 0
            work = 0L
            if (speech == 0L) speech = Native.open(Models.dir(context).path)
            val prefs = prefs()
            Native.configure(speech, Words.read(context), prefs.getBoolean("paragraphs", true), prefs.getBoolean("mixed", true))
            // automatic detection leans to the language of the keyboard in use
            Native.start(speech, prefs.getString("speech", "") ?: "", prefs.getString("board", null) ?: Locale.getDefault().language)
        }
        Thread { listen(id) }.start()
    }

    fun language(code: String) = run(turn) { Native.language(speech, code) }

    fun finish() { finishing = true }

    fun cancel() {
        turn++
        listening = false
        hush(false)
        engine.post { if (speech != 0L) Native.cancel(speech) }
        rest()
    }

    fun drop() {
        engine.removeCallbacks(unload)
        engine.post(unload)
    }

    fun release() {
        cancel()
        drop()
        worker.quitSafely()
    }

    /** The words on the panel, for Copy. */
    fun text(): String = buildString {
        for (word in state.split('\u001f').drop(1)) {
            if (word.length < 2) continue
            if (isNotEmpty() && word[1] != '1') append(' ')
            append(word.substring(2))
        }
    }

    @SuppressLint("MissingPermission") // checked before start()
    private fun listen(id: Int) {
        val rate = 16000
        var record: AudioRecord? = null
        try {
            val least = AudioRecord.getMinBufferSize(rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)
            val mic = AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, rate, AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_16BIT, maxOf(least, rate * 4))
            record = mic
            mic.startRecording()
            var stopAt = 0L
            val silence = (prefs().getString("silence", "0")?.toLongOrNull() ?: 0L) * 1000
            var loud = SystemClock.uptimeMillis()
            while (id == turn) {
                if (finishing) {
                    // a short tail, so the last syllable is not cut
                    if (stopAt == 0L) stopAt = SystemClock.uptimeMillis() + 300
                    if (SystemClock.uptimeMillis() > stopAt) break
                }
                val pcm = ShortArray(800)
                val n = mic.read(pcm, 0, pcm.size)
                check(n > 0) { "microphone read $n" }
                if (paused) { level = 0f; continue }
                var sum = 0f
                for (i in 0 until n) { val x = pcm[i] / 32768f; sum += x * x }
                level = minOf(1f, sqrt(sum / n) * 8f)
                val now = SystemClock.uptimeMillis()
                if (level > 0.08f) loud = now
                // only after something was said: a slow start is not the end
                if (silence > 0 && now - loud > silence && state.contains('\u001f')) finishing = true
                run(id) {
                    val before = SystemClock.uptimeMillis()
                    val next = Native.feed(speech, pcm, n)
                    work += SystemClock.uptimeMillis() - before
                    samples += n
                    if (next != state) {
                        state = next
                        spoken = Native.spoken(speech)
                        main.post { if (id == turn) heard() }
                    }
                }
            }
        } catch (e: Exception) {
            Log.w("Dictagram", e)
            if (id == turn) message = "The microphone is not available"
        } finally {
            record?.release()
            level = 0f
            if (id == turn) {
                listening = false
                hush(false)
            }
        }
        if (finishing) run(id) {
            click(AudioManager.FX_KEYPRESS_RETURN)
            val before = SystemClock.uptimeMillis()
            val done = Native.finish(speech, prefs().getBoolean("noPeriod", false), prefs().getBoolean("latinDigits", false))
            // numbers only, never the words: how fast this phone is
            val last = SystemClock.uptimeMillis() - before
            Log.i("Dictagram", "speech: ${samples / 16} ms of audio, $work ms recognizing, $last ms to finish")
            rest()
            main.post { if (id == turn) typed(done.substringAfter('\u001f'), done.substringBefore('\u001f')) }
        }
    }
}
