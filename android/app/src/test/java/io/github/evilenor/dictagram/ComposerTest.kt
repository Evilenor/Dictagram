package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ComposerTest {
    /** Korean letters one after another, as the keyboard joins them: only the last syllable can still change */
    private fun korean(letters: String): String {
        val out = StringBuilder()
        for (letter in letters) {
            val joined = if (out.isEmpty()) null else Composer.hangul(out.last(), letter)
            if (joined == null) out.append(letter) else out.deleteCharAt(out.lastIndex).append(joined)
        }
        return out.toString()
    }

    private fun telex(keys: String): String {
        var word = ""
        for (key in keys) word = Composer.telex(word, key) ?: (word + key)
        return word
    }

    @Test
    fun koreanLettersBuildSyllables() {
        assertEquals("한글", korean("ㅎㅏㄴㄱㅡㄹ"))
        assertEquals("안녕", korean("ㅇㅏㄴㄴㅕㅇ"))
        // two letters that make one vowel or one closing consonant
        assertEquals("과", korean("ㄱㅗㅏ"))
        assertEquals("닭", korean("ㄷㅏㄹㄱ"))
        // the closing consonant, or the second of two, opens the next syllable
        assertEquals("하나", korean("ㅎㅏㄴㅏ"))
        assertEquals("달가", korean("ㄷㅏㄹㄱㅏ"))
        // ㄸ closes no syllable
        assertEquals("하ㄸ", korean("ㅎㅏㄸ"))
    }

    @Test
    fun deleteTakesASyllableApartOneLetterAtATime() {
        assertEquals("달", Composer.hangulBack('닭'))
        assertEquals("하", Composer.hangulBack('한'))
        assertEquals("ㅎ", Composer.hangulBack('하'))
        assertEquals("고", Composer.hangulBack('과'))
        assertNull(Composer.hangulBack('ㅎ'))
    }

    @Test
    fun telexWritesVietnamese() {
        assertEquals("tiếng", telex("tieengs"))
        assertEquals("việt", telex("vieetj"))
        assertEquals("người", telex("nguowif"))
        assertEquals("đường", telex("dduowngf"))
        assertEquals("toán", telex("toans"))
        assertEquals("hòa", telex("hoaf"))
        assertEquals("quá", telex("quas"))
        assertEquals("gì", telex("gif"))
        assertEquals("của", telex("cuar"))
        assertEquals("Đà", telex("Ddaf"))
    }

    @Test
    fun aTelexKeyTypedTwiceGivesTheLetterBack() {
        assertEquals("as", telex("ass"))
        assertEquals("aa", telex("aaa"))
        assertEquals("dd", telex("ddd"))
        assertEquals("ow", telex("oww"))
        assertEquals("ma", telex("masz"))
    }
}
