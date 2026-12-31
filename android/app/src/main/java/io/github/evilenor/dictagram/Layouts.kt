package io.github.evilenor.dictagram

enum class Act {
    TEXT, SHIFT, DELETE, ENTER, SPACE, SYMBOLS, PAGE, EMOJI, LANGUAGE, MIC, SETTINGS, PASTE, TRANSLATE,
    LEFT, UP, DOWN, RIGHT, SELECT_WORDS, DELETE_SELECTED
}

/** One key. [weight] is its width in tenths of the screen, [hint] is drawn above it, [more] shows on a long press. */
class Key(
    val label: String,
    val act: Act = Act.TEXT,
    val weight: Float = 1f,
    val hint: String = "",
    val more: List<String> = emptyList(),
    val out: String = label,
)

/** The layouts, as measured on the keyboard the owner types on. No Android code, so CI can unit test them. */
object Layouts {
    /** the comma's hint: a long press starts dictation */
    const val MIC_HINT = "mic"

    private fun row(keys: String, hints: String, vararg extra: Pair<String, String>): List<Key> {
        val hint = hints.split(' ')
        val more = extra.toMap()
        return keys.split(' ').mapIndexed { i, k ->
            val h = hint.getOrElse(i) { "" }
            Key(k, hint = h, more = more[k]?.split(' ') ?: if (h.isEmpty()) emptyList() else listOf(h))
        }
    }

    private fun delete(weight: Float) = Key("delete", Act.DELETE, weight)

    private fun bottom(persian: Boolean) = listOf(
        Key("123", Act.SYMBOLS),
        Key("emoji", Act.EMOJI),
        Key(if (persian) "،" else ",", hint = MIC_HINT),
        Key(if (persian) "فارسی" else "English", Act.SPACE, 4.5f),
        Key(".", hint = if (persian) "؟!،" else ",!?",
            more = if (persian) listOf("،", "؟", "!", ":", "؛") else listOf(",", "?", "!", ":", ";")),
        Key("enter", Act.ENTER, 1.5f),
    )

    fun english(): List<List<Key>> = listOf(
        row("q w e r t y u i o p", "1 2 3 4 5 6 7 8 9 0",
            "e" to "3 é è ê ë", "y" to "6 ý ÿ", "u" to "7 ú ù û ü", "i" to "8 í ì î ï", "o" to "9 ó ò ô ö õ ø"),
        row("a s d f g h j k l", "@ # & * - + = ( )", "a" to "@ à á â ä ã å æ", "s" to "# ß ś š"),
        listOf(Key("shift", Act.SHIFT, 1.5f)) +
            row("z x c v b n m", "_ $ \" ' : ; /", "c" to "\" ç ć č", "n" to "; ñ ń") + delete(1.5f),
        bottom(false),
    )

    fun persian(): List<List<Key>> = listOf(
        row("ص ق ف غ ع ه خ ح ج چ", "۱ض ۲ ۳ ۴ ۵ ۶ ۷ ۸ ۹ ۰", "ص" to "ض ۱", "ه" to "۶ ة"),
        row("ش س ی ب ل ا ت ن م ک", "@ _ / ( ) آ ث - + &", "ی" to "/ ئ ي", "ا" to "آ أ إ", "ک" to "& ك"),
        listOf(
            Key("zwnj", hint = "؛", more = listOf("؛"), out = "\u200c"),
            Key("\u0650", hint = "\u064f", more = listOf("\u064f", "\u064e", "\u0651", "\u064b", "\u0652")),
        ) + row("ط ز ر ذ د و گ", "ظ ژ « » $ ء پ", "و" to "ء ؤ") + delete(1f),
        bottom(true),
    )

    fun symbols(page: Int, persian: Boolean): List<List<Key>> {
        val letters = if (persian) "ابپ" else "ABC"
        val question = if (persian) "؟" else "?"
        val semicolon = if (persian) "؛" else ";"
        val comma = if (persian) "،" else ","
        if (page == 0) return listOf(
            row("1 2 3 4 5 6 7 8 9 0", ""),
            row("@ # $ & _ - ( ) = %", ""),
            listOf(Key("{&=", Act.PAGE)) + row("\" * ' : / ! $question +", "") + delete(1f),
            listOf(Key(letters, Act.SYMBOLS, 1.25f), Key(comma, weight = 1.25f), Key("space", Act.SPACE, 5f),
                Key(".", weight = 1.25f), Key("enter", Act.ENTER, 1.25f)),
        )
        fun wide(keys: String) = keys.split(' ').let { all ->
            all.mapIndexed { i, k -> Key(k, weight = if (i == 0 || i == all.lastIndex) 1.5f else 1f) }
        }
        return listOf(
            wide("£ € ¥ ¢ © ® ™ ~ ¿"),
            listOf(Key("⇥", weight = 1.5f, out = "\t")) + row("[ ] { } < > ^", "") + Key("¡", weight = 1.5f),
            listOf(Key("123", Act.PAGE, 1.5f)) + row("` $semicolon ÷ \\ | ¦ ¬", "") + delete(1.5f),
            listOf(Key(letters, Act.SYMBOLS, 1.25f), Key("space", Act.SPACE, 3.5f)) + row("× § ¶ °", "") +
                Key("enter", Act.ENTER, 1.25f),
        )
    }

    fun digits(persian: Boolean): List<Key> = row(if (persian) "۱ ۲ ۳ ۴ ۵ ۶ ۷ ۸ ۹ ۰" else "1 2 3 4 5 6 7 8 9 0", "")

    /** How many characters the last [words] words before the cursor take. */
    fun wordsLength(before: CharSequence, words: Int): Int {
        var i = before.length
        repeat(words) {
            while (i > 0 && before[i - 1].isWhitespace()) i--
            while (i > 0 && !before[i - 1].isWhitespace()) i--
        }
        return before.length - i
    }
}
