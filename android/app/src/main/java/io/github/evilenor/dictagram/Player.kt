package io.github.evilenor.dictagram

import android.media.MediaPlayer
import android.util.Log
import java.io.File
import java.io.IOException

/** Plays one kept recording at a time, with pause and seek. Main thread only. */
object Player {
    private var media: MediaPlayer? = null
    private var name = ""

    private fun load(file: File): MediaPlayer? {
        if (name == file.name) media?.let { return it }
        stop()
        val made = MediaPlayer()
        try {
            file.inputStream().use { made.setDataSource(it.fd) }
            made.prepare()
        } catch (e: IOException) {
            made.release()
            Log.w("Dictagram", "player: $e")
            return null
        } catch (e: RuntimeException) {
            made.release()
            Log.w("Dictagram", "player: $e")
            return null
        }
        // played to its end: the next press starts it over
        made.setOnCompletionListener { it.seekTo(0) }
        media = made
        name = file.name
        return made
    }

    /** Plays or pauses; false when the recording cannot be played. */
    fun toggle(file: File): Boolean {
        val player = load(file) ?: return false
        if (player.isPlaying) player.pause() else start(player)
        return true
    }

    /** Goes to [part] of the recording (0 to 1) and plays from there. */
    fun seek(file: File, part: Float) {
        val player = load(file) ?: return
        player.seekTo((player.duration * part.coerceIn(0f, 0.98f)).toInt())
        if (!player.isPlaying) start(player)
    }

    private fun start(player: MediaPlayer) {
        player.start()
        Log.i("Dictagram", "playing ${player.duration} ms")
    }

    fun playing(file: File) = name == file.name && media?.isPlaying == true

    /** where it is, in ms; 0 for a recording that is not loaded */
    fun at(file: File) = if (name == file.name) media?.currentPosition ?: 0 else 0

    fun pause() {
        media?.takeIf { it.isPlaying }?.pause()
    }

    fun stop() {
        media?.release()
        media = null
        name = ""
    }
}
