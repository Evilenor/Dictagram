package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class LayoutsTest {
    private fun reachable(code: String) = Layouts.rows(Layouts.board(code)).flatten()
        .filter { it.act == Act.TEXT }.flatMap { listOf(it.out) + it.more }.toSet()

    private fun has(code: String, letters: String) {
        val keys = reachable(code)
        for (letter in letters) assertTrue("$code is missing $letter", "$letter" in keys)
    }

    @Test
    fun everyLetterOfEveryLanguageIsOnAKeyOrALongPress() {
        val latin = "abcdefghijklmnopqrstuvwxyz"
        has("en", latin)
        has("fa", "آاأإبپتثجچحخدذرزژسشصضطظعغفقکگلمنوؤهةیئء")
        has("az", "abcçdeəfgğhxıijkqlmnoöprsştuüvyzw")
        has("tr", "abcçdefgğhıijklmnoöprsştuüvyzqwx")
        has("ar", "ابتثجحخدذرزسشصضطظعغفقكلمنهويءأإآؤئةى")
        has("ru", "абвгдеёжзийклмнопрстуфхцчшщъыьэюя")
        has("uk", "абвгґдеєжзиіїйклмнопрстуфхцчшщьюя")
        has("de", latin + "äöüß")
        has("fr", latin + "éèêàçùâîôûœ")
        has("es", latin + "ñáéíóú")
        has("it", latin + "àèéìòù")
        has("pt", latin + "ãáàâçéêíóôõú")
        val harakat = "\u064b\u064c\u064d\u064e\u064f\u0650\u0651\u0652"
        has("fa", harakat + "ۀى")
        has("ar", harakat)
        has("ur", harakat + "ابپتٹثجچحخدڈذرڑزژسشصضطظعغفقکگلمنںوہھءیےآأإؤئۃۓ")
        has("el", "αβγδεζηθικλμνξοπρσςτυφχψωάέήίόύώϊϋΐΰ")
        has("he", "אבגדהוזחטיכךלמםנןסעפףצץקרשת")
        has("hy", "աբգդեզէըթժիլխծկհձղճմյնշոչպջռսվտրցւփքօֆև")
        has("ka", "აბგდევზთიკლმნოპჟრსტუფქღყშჩცძწჭხჯჰ")
        has("ml", "ൺൻർൽൾൿ")
        has("km", "ឦ")
    }

    @Test
    fun rowsFitTheScreen() {
        for (board in Layouts.boards) {
            val rows = Layouts.rows(board) + listOf(0, 1).flatMap { Layouts.symbols(it, board) }
            for (row in rows) {
                val width = row.sumOf { it.weight.toDouble() }
                // the nine-letter rows leave half a key on each side; twelve keys is the narrowest that stays usable
                assertTrue(board.code + ": " + row.joinToString { it.label }, width in 9.0..12.0)
            }
        }
    }

    @Test
    fun everyLanguageHasASpaceBarAndAWayToTheSymbols() {
        for (board in Layouts.boards) {
            val acts = Layouts.rows(board).last().map { it.act }
            assertTrue(board.code, Act.SPACE in acts && Act.SYMBOLS in acts && Act.ENTER in acts)
        }
    }

    @Test
    fun atLeastOneLanguageIsAlwaysChosen() {
        assertEquals(listOf("en", "fa"), Layouts.chosen("fa,en").map { it.code })
        assertEquals(listOf("en"), Layouts.chosen("").map { it.code })
    }

    @Test
    fun capitalsFollowTheLanguage() {
        assertEquals("İ", "i".uppercase(Layouts.board("tr").locale))
        assertEquals("İ", "i".uppercase(Layouts.board("az").locale))
        assertEquals("I", "i".uppercase(Layouts.board("en").locale))
    }

    @Test
    fun slidingFromDeleteTakesWholeWords() {
        assertEquals(5, Layouts.wordsLength("one two three", 1))
        assertEquals(10, Layouts.wordsLength("one two three ", 2))
        assertEquals(3, Layouts.wordsLength("one", 4))
        assertEquals(0, Layouts.wordsLength("one", 0))
    }
}
