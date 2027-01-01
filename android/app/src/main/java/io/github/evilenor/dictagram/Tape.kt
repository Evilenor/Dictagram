package io.github.evilenor.dictagram

import java.io.File
import java.io.IOException
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * A dictation's sound as a 16 kHz mono WAV, written while it is heard, so that a long one takes no
 * memory. Used from one thread. No Android code, so CI can unit test it.
 */
class Tape(private val file: File) {
    private var out: RandomAccessFile? = null
    private var bytes = 0
    private var full = false

    fun write(pcm: ShortArray, n: Int) {
        if (full || n <= 0 || bytes + n * 2 > LONGEST) return
        try {
            val to = out ?: open()
            val block = ByteBuffer.allocate(n * 2).order(ByteOrder.LITTLE_ENDIAN)
            block.asShortBuffer().put(pcm, 0, n)
            to.write(block.array())
            bytes += n * 2
        } catch (e: IOException) {
            // a full phone: the dictation goes on, what was written so far is kept
            full = true
        }
    }

    private fun open(): RandomAccessFile {
        file.parentFile?.mkdirs()
        val made = RandomAccessFile(file, "rw")
        out = made
        made.setLength(0)
        made.write(header(0))
        return made
    }

    /** The finished recording, or null when there is nothing worth keeping (no file is left then). */
    fun close(): File? {
        val to = out ?: return null
        out = null
        var good = bytes >= SHORTEST
        try {
            if (good) {
                to.seek(0)
                to.write(header(bytes))
            }
        } catch (e: IOException) {
            good = false
        }
        try {
            to.close()
        } catch (e: IOException) {
            good = false
        }
        if (!good) file.delete()
        return if (good) file else null
    }

    companion object {
        const val RATE = 16_000
        const val HEADER = 44
        private const val PER_SECOND = RATE * 2
        /** ten minutes, as on Windows */
        private const val LONGEST = PER_SECOND * 600
        private const val SHORTEST = PER_SECOND / 4

        fun name(time: Long): String =
            SimpleDateFormat("yyyyMMdd-HHmmss-SSS", Locale.US).format(Date(time)) + ".wav"

        fun millis(file: File): Int = (maxOf(0L, file.length() - HEADER) * 1000 / PER_SECOND).toInt()

        private fun header(data: Int): ByteArray = ByteBuffer.allocate(HEADER).order(ByteOrder.LITTLE_ENDIAN)
            .put("RIFF".toByteArray()).putInt(36 + data).put("WAVEfmt ".toByteArray()).putInt(16)
            .putShort(1).putShort(1).putInt(RATE).putInt(PER_SECOND).putShort(2).putShort(16)
            .put("data".toByteArray()).putInt(data).array()
    }
}
