package io.github.evilenor.dictagram

import android.app.Application
import android.os.Build
import android.util.Log
import java.security.KeyStore
import java.security.cert.CertificateFactory
import javax.net.ssl.HttpsURLConnection
import javax.net.ssl.SSLContext
import javax.net.ssl.TrustManagerFactory

/**
 * GitHub's certificates end at "ISRG Root X1" (Let's Encrypt), which Android before 7.1 does not
 * carry: there it travels with the app, next to the system's own roots. Without it neither the
 * language models nor updates can be downloaded on those phones.
 */
class App : Application() {
    override fun onCreate() {
        super.onCreate()
        Tongue.load(this)
        firstLanguages()
        if (Build.VERSION.SDK_INT >= 25) return
        try {
            val system = KeyStore.getInstance("AndroidCAStore").apply { load(null) }
            val roots = KeyStore.getInstance(KeyStore.getDefaultType()).apply { load(null) }
            // the system's roots only, not ones the user or another app added
            for (alias in system.aliases()) {
                if (alias.startsWith("system:")) roots.setCertificateEntry(alias, system.getCertificate(alias))
            }
            resources.openRawResource(R.raw.isrg_root_x1).use {
                roots.setCertificateEntry("isrg-x1", CertificateFactory.getInstance("X.509").generateCertificate(it))
            }
            val trust = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm()).apply { init(roots) }
            val tls = SSLContext.getInstance("TLS").apply { init(null, trust.trustManagers, null) }
            HttpsURLConnection.setDefaultSSLSocketFactory(tls.socketFactory)
        } catch (e: Exception) {
            Log.w("Dictagram", "extra root certificate: $e", e)
        }
    }

    /** A new installation types the phone's own languages; one that was here before keeps what it had. */
    @Suppress("DEPRECATION")
    private fun firstLanguages() {
        val prefs = Models.prefs(this)
        if (prefs.contains("boards")) return
        val info = packageManager.getPackageInfo(packageName, 0)
        if (info.firstInstallTime != info.lastUpdateTime) return
        val set = resources.configuration
        val phone = if (Build.VERSION.SDK_INT >= 24) (0 until set.locales.size()).map { set.locales[it].language }
        else listOf(set.locale.language)
        prefs.edit().putString("boards", Layouts.defaults(phone)).apply()
    }
}
