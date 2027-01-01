package io.github.evilenor.dictagram

import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.os.Build
import android.util.Log
import java.io.IOException
import java.io.OutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.concurrent.atomic.AtomicBoolean

/**
 * New versions from the project's GitHub releases. The download goes straight into Android's
 * installer and is committed only if its SHA-256 matches; Android itself then refuses any APK
 * that is not signed with the same key as the installed one.
 */
object Updater {
    private const val FEED = "https://api.github.com/repos/Evilenor/Dictagram/releases?per_page=50"
    private const val JOB = 1
    private val busy = AtomicBoolean(false)

    @Volatile var found: Update? = null
    @Volatile var status = ""
    /** the settings page is on screen, so Android's "install?" question may be shown */
    @Volatile var watching = false

    fun auto(c: Context) = Models.prefs(c).getBoolean("autoUpdate", true)

    fun version(c: Context): String = c.packageManager.getPackageInfo(c.packageName, 0).versionName ?: "0.0.0"

    fun allowed(c: Context) = Build.VERSION.SDK_INT < 26 || c.packageManager.canRequestPackageInstalls()

    /** Once a day while the switch is on. */
    fun schedule(c: Context) {
        val jobs = c.getSystemService(Context.JOB_SCHEDULER_SERVICE) as JobScheduler
        if (!auto(c)) return jobs.cancel(JOB)
        if (jobs.allPendingJobs.any { it.id == JOB }) return
        jobs.schedule(
            JobInfo.Builder(JOB, ComponentName(c, UpdateJob::class.java))
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                .setPeriodic(24 * 60 * 60 * 1000L)
                .setPersisted(true)
                .build()
        )
    }

    /** Asks GitHub. Blocking: never on the main thread. */
    fun check(c: Context): Update? = try {
        val link = open(FEED)
        link.setRequestProperty("Accept", "application/vnd.github+json")
        try {
            if (link.responseCode != 200) throw IOException("HTTP ${link.responseCode}")
            found = Releases.newest(link.inputStream.bufferedReader().use { it.readText() }, version(c))
        } finally {
            link.disconnect()
        }
        status = found?.let { Tongue.format("Version %s is available", it.version) }
            ?: Tongue.tr("You have the newest version")
        found
    } catch (e: Exception) {
        Log.w("Dictagram", "update check: $e", e)
        status = Stopped.cause(e, Long.MAX_VALUE)?.let { "${Tongue.tr("Could not check for updates.")} $it" }
            ?: Tongue.tr("Could not check for updates")
        null
    }

    /** Blocking. Android answers in InstallReceiver. */
    fun install(c: Context, update: Update) {
        if (!busy.compareAndSet(false, true)) return
        try {
            val installer = c.packageManager.packageInstaller
            val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
            params.setAppPackageName(c.packageName)
            params.setSize(update.size)
            // Android 12+: an app may update itself without asking, once installs from it are allowed
            if (Build.VERSION.SDK_INT >= 31) params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
            val id = installer.createSession(params)
            installer.openSession(id).use { session ->
                var committed = false
                try {
                    session.openWrite("base.apk", 0, update.size).use { out ->
                        if (fetch(update, out) != update.sha256) throw IOException("checksum mismatch")
                        session.fsync(out)
                    }
                    var flags = PendingIntent.FLAG_UPDATE_CURRENT
                    if (Build.VERSION.SDK_INT >= 31) flags = flags or PendingIntent.FLAG_MUTABLE
                    val answer = PendingIntent.getBroadcast(c, id, Intent(c, InstallReceiver::class.java), flags)
                    status = Tongue.tr("Installing")
                    session.commit(answer.intentSender)
                    committed = true
                } finally {
                    if (!committed) session.abandon()
                }
            }
        } catch (e: Exception) {
            Log.w("Dictagram", "update: $e", e)
            // the installer starts an update over, so nothing here says that it continues
            status = "${Tongue.tr("Update failed.")} ${Stopped.cause(e, c.filesDir.usableSpace) ?: e.message.orEmpty()}".trim()
        } finally {
            busy.set(false)
        }
    }

    private fun open(url: String) = (URL(url).openConnection() as HttpURLConnection).apply {
        connectTimeout = 20_000
        readTimeout = 30_000
        setRequestProperty("User-Agent", "Dictagram-Android")
    }

    private fun fetch(update: Update, to: OutputStream): String {
        val digest = MessageDigest.getInstance("SHA-256")
        val link = open(update.url)
        try {
            if (link.responseCode != 200) throw IOException("HTTP ${link.responseCode}")
            var have = 0L
            link.inputStream.use { from ->
                val buffer = ByteArray(65536)
                while (true) {
                    val n = from.read(buffer)
                    if (n < 0) break
                    have += n
                    if (have > update.size) throw IOException("larger than expected")
                    digest.update(buffer, 0, n)
                    to.write(buffer, 0, n)
                    status = Tongue.format("Downloading %d%%", have * 100 / update.size)
                }
            }
            if (have != update.size) throw IOException("incomplete")
        } finally {
            link.disconnect()
        }
        return digest.digest().joinToString("") { "%02x".format(it) }
    }

    /** For the cases Android will not install quietly: a note that opens the settings page. */
    fun announce(c: Context) {
        val notes = c.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        val builder = if (Build.VERSION.SDK_INT >= 26) {
            notes.createNotificationChannel(android.app.NotificationChannel("updates", Tongue.tr("Updates"),
                NotificationManager.IMPORTANCE_LOW))
            Notification.Builder(c, "updates")
        } else {
            @Suppress("DEPRECATION") Notification.Builder(c)
        }
        var flags = PendingIntent.FLAG_UPDATE_CURRENT
        if (Build.VERSION.SDK_INT >= 23) flags = flags or PendingIntent.FLAG_IMMUTABLE
        builder.setSmallIcon(android.R.drawable.stat_sys_download_done)
            .setContentTitle(Tongue.tr("Dictagram update"))
            .setContentText(Tongue.tr("A new version is ready. Tap to install."))
            .setContentIntent(PendingIntent.getActivity(c, 0, Intent(c, SettingsActivity::class.java), flags))
            .setAutoCancel(true)
        notes.notify(1, builder.build())
    }
}

/** The daily look. Never replaces the app while the keyboard is open. */
class UpdateJob : JobService() {
    override fun onStartJob(job: JobParameters): Boolean {
        Thread {
            val update = Updater.check(applicationContext)
            if (update != null && !DictagramIme.visible) {
                if (Build.VERSION.SDK_INT >= 31 && Updater.allowed(applicationContext)) {
                    Updater.install(applicationContext, update)
                } else {
                    Updater.announce(applicationContext)
                }
            }
            jobFinished(job, false)
        }.start()
        return true
    }

    override fun onStopJob(job: JobParameters) = false
}

class InstallReceiver : BroadcastReceiver() {
    override fun onReceive(c: Context, answer: Intent) {
        val result = answer.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
        if (result == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            @Suppress("DEPRECATION")
            val question = answer.getParcelableExtra<Intent>(Intent.EXTRA_INTENT) ?: return
            if (Updater.watching) c.startActivity(question.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) else Updater.announce(c)
        } else if (result != PackageInstaller.STATUS_SUCCESS) {
            Updater.status = Tongue.format("Update failed: %s",
                answer.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE) ?: result)
        }
    }
}
