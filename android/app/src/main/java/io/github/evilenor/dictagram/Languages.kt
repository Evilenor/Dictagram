package io.github.evilenor.dictagram

/** Which way to translate. No Android code, so CI can unit test it. */
object Languages {
    private val LATIN = ("en fr de es it pt nl sv no da pl cs sk ro sq hu fi et id ms tr az uz vi af is hr bs sl " +
        "lt lv ku tk").split(' ').toSet()
    private val CYRILLIC = "ru uk be bg sr mk kk ky tg tt ba mn".split(' ').toSet()

    private fun script(c: Char) = when (c) {
        in '\u0600'..'\u06ff' -> "arabic"
        in '\u0400'..'\u04ff' -> "cyrillic"
        in '\u3040'..'\u30ff' -> "kana"
        in '\u4e00'..'\u9fff' -> "han"
        in '\uac00'..'\ud7af' -> "hangul"
        in '\u0900'..'\u097f' -> "devanagari"
        in '\u0590'..'\u05ff' -> "hebrew"
        in '\u0370'..'\u03ff' -> "greek"
        else -> "latin"
    }

    /**
     * The language of typed text, told by its script and the letters only some languages have.
     * [hint] is the chosen speech language: it wins when nothing in the text speaks against it. "" without letters.
     */
    fun guess(text: String, hint: String = ""): String {
        val count = text.filter { it.isLetter() }.groupingBy { script(it) }.eachCount()
        val most = count.maxByOrNull { it.value }?.key ?: return ""
        fun has(letters: String) = text.any { it in letters }
        return when {
            // Japanese is written with Chinese characters too
            "kana" in count -> "ja"
            most == "han" -> "zh"
            most == "hangul" -> "ko"
            most == "devanagari" -> if (hint == "mr") "mr" else "hi"
            most == "hebrew" -> "he"
            most == "greek" -> "el"
            most == "arabic" -> when {
                hint == "ur" || hint == "ar" -> hint
                // Arabic kaf, yeh and teh marbuta, and none of the four Persian letters
                has("\u0643\u064a\u0629") && !has("\u067e\u0686\u0698\u06af") -> "ar"
                else -> "fa"
            }
            most == "cyrillic" -> when {
                has("\u0456\u0457\u0454\u0491") -> "uk"
                hint in CYRILLIC -> hint
                else -> "ru"
            }
            has("\u0259\u018f") -> "az"
            has("\u011f\u0131\u015f\u0130\u011e\u015e") -> if (hint == "az") "az" else "tr"
            has("\u00df") -> "de"
            hint in LATIN -> hint
            else -> "en"
        }
    }

    /** Where typed text goes: to the chosen [target], and back to English or Persian if it is in it already. */
    fun other(from: String, target: String) = when {
        target.isNotEmpty() && target != from -> target
        from == "en" -> "fa"
        else -> "en"
    }

    /** The files one direction needs. */
    fun needed(from: String, to: String) = listOf("core", from, "${from}_in", to, "${to}_out").map { "$it.ttpack" }

    /** The written forms a language comes in, the translator's usual one first. A form's place is its number. */
    val FORMS = mapOf(
        "en" to listOf("American", "British", "Australian", "Canadian"),
        "zh" to listOf("Simplified", "Taiwan", "Hong Kong"),
        "es" to listOf("Latin American", "Spain", "Argentina"),
        "ar" to listOf("Standard", "Egyptian", "Levantine", "Gulf"),
        "de" to listOf("Germany", "Austria", "Switzerland"),
        "fr" to listOf("France", "Canada"),
        "pt" to listOf("Brazil", "Portugal"),
        "sr" to listOf("Cyrillic", "Latin"),
        "uz" to listOf("Latin", "Cyrillic"),
    )

    /**
     * How a translation should sound, as the translator's bit mask. [speaker] is "m", "f" or "";
     * [listener] may also be "many"; [tone] is "formal", "informal" or ""; [form] is a place in [FORMS].
     */
    fun mask(to: String, speaker: String, listener: String, tone: String, form: Int): Int {
        var mask = when (speaker) {
            "f" -> 1
            "m" -> 32
            else -> 0
        }
        mask = mask or when (listener) {
            "f" -> 16
            "m" -> 64
            "many" -> 8
            else -> 0
        }
        mask = mask or when (tone) {
            "informal" -> 2
            "formal" -> 4
            else -> 0
        }
        val forms = FORMS[to]?.size ?: 1
        return mask or (form.coerceIn(0, forms - 1) shl 7)
    }
}
