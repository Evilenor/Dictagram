package io.github.evilenor.dictagram

import java.net.ConnectException
import java.net.NoRouteToHostException
import java.net.SocketException
import java.net.SocketTimeoutException
import java.net.UnknownHostException
import java.util.concurrent.ConcurrentHashMap
import javax.net.ssl.SSLException

/** Why a download stopped, in words a person can act on. No Android code, so CI can unit test it. */
object Stopped {
    /** below this the phone is taken to be full */
    private const val FULL = 20_000_000L
    private const val DAMAGED = "checksum mismatch"
    private val kept = ConcurrentHashMap<String, String>()

    /** [free] is what is left on the phone, in bytes. */
    fun note(key: String, e: Throwable, free: Long) {
        kept[key] = reason(e, free)
    }

    fun why(key: String) = kept[key] ?: reason(Exception(), Long.MAX_VALUE)

    /** What went wrong, as one sentence; null when there is nothing a person could do about it. */
    fun cause(e: Throwable, free: Long): String? {
        val said = e.message.orEmpty()
        return when {
            said == DAMAGED -> Tongue.tr("The file arrived damaged.")
            free < FULL || "ENOSPC" in said -> Tongue.tr("The phone is out of space. Free some first.")
            e is UnknownHostException || e is ConnectException || e is NoRouteToHostException ->
                Tongue.tr("No internet connection.")
            e is SocketTimeoutException -> Tongue.tr("The connection is too slow.")
            e is SocketException -> Tongue.tr("The connection was cut.")
            e is SSLException -> Tongue.tr("No secure connection. Check the phone's date and time.")
            said.startsWith("HTTP ") -> Tongue.format("The server answered %s.", said)
            else -> null
        }
    }

    /** For a download that keeps its half-fetched file. */
    fun reason(e: Throwable, free: Long): String {
        // a damaged file is thrown away, so asking again starts it over
        if (e.message == DAMAGED) return "${cause(e, free)} ${Tongue.tr("Try again.")}"
        return "${cause(e, free) ?: Tongue.tr("The download stopped.")} ${Tongue.tr("It continues where it was.")}"
    }

    /** The first sentence of [why], for a button in the keyboard's narrow row. */
    fun brief(key: String) = why(key).substringBefore(". ").trimEnd('.') + ". " + Tongue.tr("Try again")
}
