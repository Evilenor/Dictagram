package io.github.evilenor.dictagram

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.database.Cursor
import android.database.MatrixCursor
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.OpenableColumns
import android.util.Log
import java.io.File
import java.io.FileNotFoundException
import java.io.FileOutputStream
import java.io.IOException
import java.security.MessageDigest

/** Copied pictures. We keep our own copy: the right to read the original ends with the next copy. */
object Pics {
    private const val LARGEST = 15L * 1024 * 1024
    private val NAME = Regex("[0-9a-f]{64}\\.(png|jpg|gif|webp)")
    private val TYPES = mapOf("png" to "image/png", "jpg" to "image/jpeg", "gif" to "image/gif", "webp" to "image/webp")

    fun dir(c: Context) = File(c.filesDir, "pics")
    fun mime(name: String) = TYPES[name.substringAfterLast('.')].orEmpty()
    fun file(c: Context, name: String) = if (NAME.matches(name)) File(dir(c), name) else null
    fun authority(c: Context) = c.packageName + ".pics"
    fun uri(c: Context, name: String): Uri = Uri.parse("content://${authority(c)}/$name")

    /** Copies the picture at [from] in and returns its name, or null. Not for the main thread. */
    fun keep(c: Context, from: Uri): String? {
        // content only: a file: address could point at this app's own private files
        if (from.scheme != "content" || from.authority == authority(c)) return null
        val part = File(dir(c), "in.part")
        try {
            val type = c.contentResolver.getType(from)
            val ext = TYPES.entries.firstOrNull { it.value == type }?.key ?: return null
            dir(c).mkdirs()
            val hash = MessageDigest.getInstance("SHA-256")
            val input = c.contentResolver.openInputStream(from) ?: return null
            input.use {
                FileOutputStream(part).use { out ->
                    val buffer = ByteArray(65536)
                    var total = 0L
                    while (true) {
                        val n = input.read(buffer)
                        if (n < 0) break
                        total += n
                        if (total > LARGEST) throw IOException("picture too large")
                        hash.update(buffer, 0, n)
                        out.write(buffer, 0, n)
                    }
                    out.fd.sync()
                }
            }
            val name = hash.digest().joinToString("") { "%02x".format(it) } + ".$ext"
            return if (part.renameTo(File(dir(c), name))) name else null
        } catch (e: IOException) {
            Log.w("Dictagram", "a copied picture was not kept: ${e.javaClass.simpleName}")
        } catch (e: RuntimeException) {
            // another app's provider may refuse or fail in its own way: a keyboard must not die of it
            Log.w("Dictagram", "a copied picture could not be read: ${e.javaClass.simpleName}")
        } finally {
            part.delete()
        }
        return null
    }

    /** No side longer than [side] pixels: the pins have no limit, so each small copy must stay small. */
    fun thumb(file: File, side: Int): Bitmap? {
        val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(file.path, size)
        var sample = 1
        while (maxOf(size.outWidth, size.outHeight) / (sample * 2) >= side) sample *= 2
        val read = BitmapFactory.decodeFile(file.path, BitmapFactory.Options().apply { inSampleSize = sample })
            ?: return null
        val long = maxOf(read.width, read.height)
        if (long <= side) return read
        return Bitmap.createScaledBitmap(read, maxOf(1, read.width * side / long),
            maxOf(1, read.height * side / long), true)
    }
}

/** Hands a kept picture to the app it is pasted into. Not exported: each paste grants its one address. */
class PicProvider : ContentProvider() {
    private fun pic(uri: Uri) = uri.lastPathSegment?.let { Pics.file(context!!, it) }?.takeIf { it.isFile }

    override fun onCreate() = true

    override fun getType(uri: Uri): String? = pic(uri)?.let { Pics.mime(it.name) }

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        if (mode != "r") throw FileNotFoundException("read only")
        return ParcelFileDescriptor.open(pic(uri) ?: throw FileNotFoundException(), ParcelFileDescriptor.MODE_READ_ONLY)
    }

    override fun query(uri: Uri, projection: Array<out String>?, selection: String?, args: Array<out String>?,
                       sort: String?): Cursor? {
        val file = pic(uri) ?: return null
        val columns: Array<String> = projection?.map { it }?.toTypedArray()
            ?: arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE)
        return MatrixCursor(columns).apply {
            addRow(columns.map {
                when (it) {
                    OpenableColumns.DISPLAY_NAME -> "picture." + file.extension
                    OpenableColumns.SIZE -> file.length()
                    else -> null
                }
            })
        }
    }

    override fun insert(uri: Uri, values: ContentValues?): Uri? = null
    override fun delete(uri: Uri, selection: String?, args: Array<out String>?) = 0
    override fun update(uri: Uri, values: ContentValues?, selection: String?, args: Array<out String>?) = 0
}
