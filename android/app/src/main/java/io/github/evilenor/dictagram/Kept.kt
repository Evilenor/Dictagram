package io.github.evilenor.dictagram

import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream

/**
 * What the Files page holds, written down so that it is still there after Android has closed the app:
 * a long recording takes long to read. No Android code, so CI can unit test it.
 */
internal data class Kept(
    /** it was still being read when this was written */
    val working: Boolean,
    val name: String,
    val note: String,
    val language: String,
    val words: String,
    val edited: String,
    val editedStyle: String,
    val told: String,
    val toldInto: String,
    val toldOf: String,
    val toldMask: Int,
) {
    fun write(out: OutputStream) {
        val to = DataOutputStream(out)
        to.writeInt(VERSION)
        to.writeBoolean(working)
        to.writeInt(toldMask)
        for (text in listOf(name, note, language, words, edited, editedStyle, told, toldInto, toldOf)) {
            val bytes = text.toByteArray()
            to.writeInt(bytes.size)
            to.write(bytes)
        }
        to.flush()
    }

    companion object {
        private const val VERSION = 1
        // far more than the words of a day of speech; a damaged length must not ask for all the memory
        private const val MOST = 32 * 1024 * 1024

        /** Null for anything that is not a whole file of this version. */
        fun read(input: InputStream): Kept? = try {
            val from = DataInputStream(input)
            if (from.readInt() != VERSION) null else {
                val working = from.readBoolean()
                val mask = from.readInt()
                val texts = List(9) {
                    val size = from.readInt()
                    if (size < 0 || size > MOST) throw IOException("damaged")
                    val bytes = ByteArray(size)
                    from.readFully(bytes)
                    String(bytes)
                }
                Kept(working, texts[0], texts[1], texts[2], texts[3], texts[4], texts[5], texts[6], texts[7], texts[8], mask)
            }
        } catch (e: IOException) {
            null
        }
    }
}
