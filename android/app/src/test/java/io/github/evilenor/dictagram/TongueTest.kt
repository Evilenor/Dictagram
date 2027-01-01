package io.github.evilenor.dictagram

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Test

class TongueTest {
    private val files = Tongue.LANGUAGES.map { it.first }.filter { it != "en" }
        .map { File("src/main/assets/ui/$it.tsv") }

    private fun pairs(file: File) = file.readText().lines().map { it.trimEnd('\r') }
        .filter { it.isNotEmpty() && !it.startsWith("#") }

    private fun gaps(text: String) = Regex("%[sd]").findAll(text).map { it.value }.toList()

    @Test fun everyLineIsOnePairWithItsGapsInOrder() {
        for (file in files) for (line in pairs(file)) {
            val parts = line.split('\t')
            assertEquals("${file.name}: $line", 2, parts.size)
            assertEquals("${file.name}: $line", gaps(parts[0]), gaps(parts[1]))
        }
    }

    @Test fun noWordIsTranslatedTwice() {
        for (file in files) assertEquals(file.name, pairs(file).size, Tongue.parse(file.readText()).size)
    }

    @Test fun thePhonesLanguageIsUsedUntilOneIsChosen() {
        assertEquals("fa", Tongue.pick("", "fa"))
        assertEquals("en", Tongue.pick("", "de"))
        assertEquals("en", Tongue.pick("en", "fa"))
    }
}
