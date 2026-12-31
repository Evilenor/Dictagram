package io.github.evilenor.dictagram

import java.util.Locale

enum class Act {
    TEXT, SHIFT, DELETE, ENTER, SPACE, SYMBOLS, PAGE, EMOJI, LANGUAGE, MIC, SETTINGS, PASTE, TRANSLATE,
    LEFT, UP, DOWN, RIGHT, SELECT_WORDS, DELETE_SELECTED,
    /** one-handed typing: the keys move aside, or back to full width */
    HAND,
    /** an offered word, the way back to the toolbar, and an empty place among the words */
    SUGGEST, TOOLS, NONE,
    /** the text just copied, offered above the keys */
    CLIP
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

/** A language the keyboard types. [name] is written on its space bar. */
class Board(val code: String, val name: String, val english: String, val rtl: Boolean = false) {
    /** capitals follow the language: i becomes İ in Turkish and Azerbaijani */
    val locale = Locale(code)
}

/** The layouts, as measured on the keyboard the owner types on. No Android code, so CI can unit test them. */
object Layouts {
    /** the comma's hint: a long press starts dictation */
    const val MIC_HINT = "mic"

    val boards = listOf(
        Board("en", "English", "English"),
        Board("fa", "فارسی", "Persian", true),
        Board("az", "Azərbaycanca", "Azerbaijani"),
        Board("tr", "Türkçe", "Turkish"),
        Board("ar", "العربية", "Arabic", true),
        Board("ru", "Русский", "Russian"),
        Board("uk", "Українська", "Ukrainian"),
        Board("de", "Deutsch", "German"),
        Board("fr", "Français", "French"),
        Board("es", "Español", "Spanish"),
        Board("it", "Italiano", "Italian"),
        Board("pt", "Português", "Portuguese"),
    )

    fun board(code: String) = boards.firstOrNull { it.code == code } ?: boards[0]

    /** "en,fa" -> those boards, in the order of the list above; never empty */
    fun chosen(codes: String): List<Board> {
        val wanted = codes.split(',')
        return boards.filter { it.code in wanted }.ifEmpty { listOf(boards[0]) }
    }

    private fun row(keys: String, hints: String, vararg extra: Pair<String, String>): List<Key> {
        val hint = hints.split(' ')
        val more = extra.toMap()
        return keys.split(' ').mapIndexed { i, k ->
            val h = hint.getOrElse(i) { "" }
            Key(k, hint = h, more = more[k]?.split(' ') ?: if (h.isEmpty()) emptyList() else listOf(h))
        }
    }

    private fun delete(weight: Float) = Key("delete", Act.DELETE, weight)

    private fun arabicScript(board: Board) = board.code == "fa" || board.code == "ar"

    private fun bottom(board: Board): List<Key> {
        val arabic = arabicScript(board)
        return listOf(
            Key("123", Act.SYMBOLS),
            Key("emoji", Act.EMOJI),
            Key(if (arabic) "،" else ",", hint = MIC_HINT),
            Key(board.name, Act.SPACE, 4.5f),
            Key(".", hint = if (arabic) "؟!،" else ",!?",
                more = if (arabic) listOf("،", "؟", "!", ":", "؛") else listOf(",", "?", "!", ":", ";")),
            Key("enter", Act.ENTER, 1.5f),
        )
    }

    private val ACCENTS = mapOf(
        "a" to "à á â ä ã å æ ə", "c" to "ç ć č", "d" to "ď", "e" to "é è ê ë ə", "g" to "ğ", "i" to "í ì î ï ı",
        "l" to "ł", "n" to "ñ ń", "o" to "ó ò ô ö õ ø œ", "r" to "ř", "s" to "ß ś š ş", "t" to "ť",
        "u" to "ú ù û ü", "y" to "ý ÿ", "z" to "ž ź ż",
    )

    /** Three rows of letters: digits over the first, signs over the second and third. */
    private fun letters(first: String, second: String, third: String, own: Map<String, String> = emptyMap()): List<List<Key>> {
        val accents = ACCENTS + own
        fun cells(keys: String, hints: String): List<Key> {
            val hint = hints.split(' ')
            return keys.split(' ').mapIndexed { i, k ->
                val h = hint.getOrElse(i) { "" }
                val more = (listOf(h) + accents[k].orEmpty().split(' ')).filter { it.isNotEmpty() && it != k }
                Key(k, hint = h, more = more)
            }
        }
        return listOf(
            cells(first, "1 2 3 4 5 6 7 8 9 0"),
            cells(second, "@ # & * - + = ( )"),
            listOf(Key("shift", Act.SHIFT, 1.5f)) + cells(third, "_ $ \" ' : ; /") + delete(1.5f),
        )
    }

    private fun persian(): List<List<Key>> = listOf(
        row("ص ق ف غ ع ه خ ح ج چ", "۱ض ۲ ۳ ۴ ۵ ۶ ۷ ۸ ۹ ۰", "ص" to "ض ۱", "ه" to "۶ ة"),
        row("ش س ی ب ل ا ت ن م ک", "@ _ / ( ) آ ث - + &", "ی" to "/ ئ ي", "ا" to "آ أ إ", "ک" to "& ك"),
        listOf(
            Key("zwnj", hint = "؛", more = listOf("؛"), out = "\u200c"),
            Key("\u0650", hint = "\u064f", more = listOf("\u064f", "\u064e", "\u0651", "\u064b", "\u0652")),
        ) + row("ط ز ر ذ د و گ", "ظ ژ « » $ ء پ", "و" to "ء ؤ") + delete(1f),
    )

    private fun arabic(): List<List<Key>> = listOf(
        row("ض ص ث ق ف غ ع ه خ ح ج", "١ ٢ ٣ ٤ ٥ ٦ ٧ ٨ ٩ ٠", "ه" to "٨ ة", "ف" to "٥ ڤ", "ج" to "چ"),
        row("ش س ي ب ل ا ت ن م ك ط", "", "ي" to "ئ ى", "ب" to "پ", "ا" to "أ إ آ", "ك" to "گ"),
        row("ذ ء ؤ ر ى ة و ز ظ د", "", "ء" to "\u064e \u0650 \u064f \u0651 \u0652 \u064b", "ز" to "ژ") + delete(1f),
    )

    /** The rows of a language, with the bottom row. */
    fun rows(board: Board): List<List<Key>> = when (board.code) {
        "fa" -> persian()
        "ar" -> arabic()
        "az" -> letters("q ü e r t y u i o p ö ğ", "a s d f g h j k l ı ə", "z x c v b n m ç ş", mapOf("ü" to "w"))
        "tr" -> letters("q w e r t y u ı o p ğ ü", "a s d f g h j k l ş i", "z x c v b n m ö ç")
        "ru" -> letters("й ц у к е н г ш щ з х", "ф ы в а п р о л д ж э", "я ч с м и т ь б ю",
            mapOf("е" to "ё", "ь" to "ъ"))
        "uk" -> letters("й ц у к е н г ш щ з х ї", "ф і в а п р о л д ж є", "я ч с м и т ь б ю",
            mapOf("г" to "ґ", "є" to "'"))
        "de" -> letters("q w e r t z u i o p ü", "a s d f g h j k l ö ä", "y x c v b n m")
        "fr" -> letters("a z e r t y u i o p", "q s d f g h j k l m", "w x c v b n '")
        "es" -> letters("q w e r t y u i o p", "a s d f g h j k l ñ", "z x c v b n m")
        "pt" -> letters("q w e r t y u i o p", "a s d f g h j k l ç", "z x c v b n m")
        else -> letters("q w e r t y u i o p", "a s d f g h j k l", "z x c v b n m")
    } + listOf(bottom(board))

    fun symbols(page: Int, board: Board): List<List<Key>> {
        val arabic = arabicScript(board)
        val letters = when (board.code) {
            "fa" -> "ابپ"
            "ar" -> "أبج"
            "ru", "uk" -> "АБВ"
            else -> "ABC"
        }
        val question = if (arabic) "؟" else "?"
        val semicolon = if (arabic) "؛" else ";"
        val comma = if (arabic) "،" else ","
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

    fun digits(board: Board): List<Key> = row(when (board.code) {
        "fa" -> "۱ ۲ ۳ ۴ ۵ ۶ ۷ ۸ ۹ ۰"
        "ar" -> "١ ٢ ٣ ٤ ٥ ٦ ٧ ٨ ٩ ٠"
        else -> "1 2 3 4 5 6 7 8 9 0"
    }, "")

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
