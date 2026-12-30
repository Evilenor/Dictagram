package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ReleasesTest {
    private fun release(
        tag: String,
        prerelease: Boolean = false,
        digest: String = "sha256:ab",
        host: String = "https://github.com/Evilenor/Dictagram/releases/download",
    ) = """{"tag_name":"$tag","prerelease":$prerelease,"draft":false,"assets":[{"name":"${Releases.ASSET}",
        "size":5,"digest":"$digest","browser_download_url":"$host/$tag/${Releases.ASSET}"}]}"""

    private fun newest(vararg releases: String) = Releases.newest(releases.joinToString(",", "[", "]"), "0.1.0")

    @Test
    fun takesTheNewestAndroidReleaseAndIgnoresWindows() {
        val found = newest(release("v9.9.9"), release("android-v0.10.0"), release("android-v0.2.0"))
        assertEquals("0.10.0", found?.version)
        assertEquals("ab", found?.sha256)
    }

    @Test
    fun nothingWhenUpToDate() {
        assertNull(newest(release("android-v0.1.0"), release("android-v0.0.9")))
    }

    @Test
    fun refusesWhatItCannotTrust() {
        assertNull(
            newest(
                release("android-v0.2.0", prerelease = true),
                release("android-v0.3.0", digest = ""),
                release("android-v0.4.0", host = "https://example.com"),
                release("android-vnext"),
            )
        )
    }

    @Test
    fun versionNumbers() {
        assertEquals(10203, Releases.code("1.2.3"))
        assertEquals(0, Releases.code("1.2"))
        assertEquals(0, Releases.code("1.2.300"))
    }
}
