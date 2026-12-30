package io.github.evilenor.dictagram

import org.json.JSONArray

class Update(val version: String, val url: String, val size: Long, val sha256: String)

/** Picks the newest Android release out of GitHub's list. The Windows releases share it and are skipped by their tag. */
object Releases {
    private const val TAG = "android-v"
    const val ASSET = "Dictagram-android.apk"
    private const val HOME = "https://github.com/Evilenor/Dictagram/releases/download/"

    /** "1.2.3" -> 10203, the same number the APK carries as its versionCode; 0 for anything else. */
    fun code(version: String): Int {
        val n = version.split('.').map { it.toIntOrNull() ?: return 0 }
        if (n.size != 3 || n.any { it !in 0..99 }) return 0
        return n[0] * 10_000 + n[1] * 100 + n[2]
    }

    fun newest(json: String, current: String): Update? {
        val list = JSONArray(json)
        var best: Update? = null
        var top = code(current)
        for (i in 0 until list.length()) {
            val release = list.getJSONObject(i)
            val tag = release.optString("tag_name")
            if (release.optBoolean("draft") || release.optBoolean("prerelease") || !tag.startsWith(TAG)) continue
            val version = tag.removePrefix(TAG)
            val assets = release.optJSONArray("assets") ?: continue
            for (j in 0 until assets.length()) {
                val asset = assets.getJSONObject(j)
                val url = asset.optString("browser_download_url")
                val digest = asset.optString("digest")
                val size = asset.optLong("size")
                // no checksum, or not from this project: not an update
                if (asset.optString("name") != ASSET || !url.startsWith(HOME) || !digest.startsWith("sha256:") || size <= 0) continue
                if (code(version) > top) {
                    top = code(version)
                    best = Update(version, url, size, digest.removePrefix("sha256:"))
                }
            }
        }
        return best
    }
}
