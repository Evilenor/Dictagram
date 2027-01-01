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

/**
 * One key. [weight] is its width in tenths of the screen, [hint] is drawn above it, [more] shows on a long press,
 * and [up] is what shift writes on a layout whose letters have no capitals.
 */
class Key(
    val label: String,
    val act: Act = Act.TEXT,
    val weight: Float = 1f,
    val hint: String = "",
    val more: List<String> = emptyList(),
    val out: String = label,
    val up: String = "",
)

/**
 * A language the keyboard types. [name] is written on its space bar, [abc] leads back from the symbols.
 * Without [cased] letters shift is only for a layout's second layer, and no sentence starts with it.
 */
class Board(
    val code: String,
    val name: String,
    val english: String,
    val rtl: Boolean = false,
    val abc: String = "ABC",
    val cased: Boolean = true,
) {
    /** capitals follow the language: i becomes İ in Turkish and Azerbaijani */
    val locale = Locale(code)
}

/** The layouts, as measured on the keyboard the owner types on. No Android code, so CI can unit test them. */
/** The language's name as the pages say it; in English, with the variant the keyboard list gives it. */
fun Board.shown(): String = if (Tongue.code == "en") english
else java.util.Locale(code.substringBefore('-')).getDisplayLanguage(java.util.Locale(Tongue.code))
    .let { if ('(' in english || it.isEmpty() || it == code) english else it }

object Layouts {
    /** the comma's hint: a long press starts dictation */
    const val MIC_HINT = "mic"

    private fun latin(code: String, name: String, english: String) = Board(code, name, english)
    private fun cyrillic(code: String, name: String, english: String) = Board(code, name, english, abc = "АБВ")
    private fun script(code: String, name: String, english: String, abc: String, rtl: Boolean = false) =
        Board(code, name, english, rtl, abc, cased = false)

    /** every language that is spoken or translated, except those whose writing needs a converter (zh, yue, ja) */
    val boards = listOf(
        latin("en", "English", "English"),
        script("fa", "فارسی", "Persian", "ابپ", rtl = true),
        latin("az", "Azərbaycanca", "Azerbaijani"),
        latin("tr", "Türkçe", "Turkish"),
        script("ar", "العربية", "Arabic", "أبج", rtl = true),
        cyrillic("ru", "Русский", "Russian"),
        cyrillic("uk", "Українська", "Ukrainian"),
        latin("de", "Deutsch", "German"),
        latin("fr", "Français", "French"),
        latin("es", "Español", "Spanish"),
        latin("it", "Italiano", "Italian"),
        latin("pt", "Português", "Portuguese"),
        latin("af", "Afrikaans", "Afrikaans"),
        latin("sq", "Shqip", "Albanian"),
        script("am", "አማርኛ", "Amharic", "ሀለሐ"),
        Board("hy", "Հայերեն", "Armenian", abc = "ԱԲԳ"),
        script("as", "অসমীয়া", "Assamese", "কখগ"),
        cyrillic("ba", "Башҡортса", "Bashkir"),
        cyrillic("be", "Беларуская", "Belarusian"),
        script("bn", "বাংলা", "Bangla", "কখগ"),
        latin("bs", "Bosanski", "Bosnian"),
        cyrillic("bg", "Български", "Bulgarian"),
        script("my", "မြန်မာ", "Burmese", "ကခဂ"),
        latin("ca", "Català", "Catalan"),
        latin("hr", "Hrvatski", "Croatian"),
        latin("cs", "Čeština", "Czech"),
        latin("da", "Dansk", "Danish"),
        latin("nl", "Nederlands", "Dutch"),
        latin("et", "Eesti", "Estonian"),
        latin("tl", "Filipino", "Filipino"),
        latin("fi", "Suomi", "Finnish"),
        latin("gl", "Galego", "Galician"),
        script("ka", "ქართული", "Georgian", "აბგ"),
        Board("el", "Ελληνικά", "Greek", abc = "ΑΒΓ"),
        script("gu", "ગુજરાતી", "Gujarati", "કખગ"),
        script("he", "עברית", "Hebrew", "אבג", rtl = true),
        script("hi", "हिन्दी", "Hindi", "कखग"),
        latin("hu", "Magyar", "Hungarian"),
        latin("is", "Íslenska", "Icelandic"),
        latin("id", "Indonesia", "Indonesian"),
        latin("jv", "Basa Jawa", "Javanese"),
        script("kn", "ಕನ್ನಡ", "Kannada", "ಕಖಗ"),
        cyrillic("kk", "Қазақ", "Kazakh"),
        script("km", "ខ្មែរ", "Khmer", "កខគ"),
        script("ko", "한국어", "Korean", "한글"),
        latin("ku", "Kurdî", "Kurdish"),
        cyrillic("ky", "Кыргызча", "Kyrgyz"),
        script("lo", "ລາວ", "Lao", "ກຂຄ"),
        latin("lv", "Latviešu", "Latvian"),
        latin("lt", "Lietuvių", "Lithuanian"),
        cyrillic("mk", "Македонски", "Macedonian"),
        latin("ms", "Melayu", "Malay"),
        script("ml", "മലയാളം", "Malayalam", "കഖഗ"),
        latin("mt", "Malti", "Maltese"),
        script("mr", "मराठी", "Marathi", "कखग"),
        cyrillic("mn", "Монгол", "Mongolian"),
        script("ne", "नेपाली", "Nepali", "कखग"),
        latin("no", "Norsk", "Norwegian"),
        script("or", "ଓଡ଼ିଆ", "Odia", "କଖଗ"),
        script("ps", "پښتو", "Pashto", "ابپ", rtl = true),
        latin("pl", "Polski", "Polish"),
        script("pa", "ਪੰਜਾਬੀ", "Punjabi", "ਕਖਗ"),
        latin("ro", "Română", "Romanian"),
        cyrillic("sr", "Српски", "Serbian"),
        script("si", "සිංහල", "Sinhala", "කඛග"),
        latin("sk", "Slovenčina", "Slovak"),
        latin("sl", "Slovenščina", "Slovenian"),
        latin("so", "Soomaali", "Somali"),
        latin("sv", "Svenska", "Swedish"),
        cyrillic("tg", "Тоҷикӣ", "Tajik"),
        script("ta", "தமிழ்", "Tamil", "கஙச"),
        cyrillic("tt", "Татарча", "Tatar"),
        script("te", "తెలుగు", "Telugu", "కఖగ"),
        script("th", "ไทย", "Thai", "กขค"),
        latin("tk", "Türkmen", "Turkmen"),
        script("ur", "اردو", "Urdu", "ابپ", rtl = true),
        latin("uz", "Oʻzbek", "Uzbek"),
        latin("vi", "Tiếng Việt", "Vietnamese"),
        latin("cy", "Cymraeg", "Welsh"),
    )

    private val byCode = boards.associateBy { it.code }

    fun board(code: String) = byCode[code] ?: boards[0]

    /** "en,fa" -> those boards, in the order of the list above; never empty */
    fun chosen(codes: String): List<Board> {
        val wanted = codes.split(',').toSet()
        return boards.filter { it.code in wanted }.ifEmpty { listOf(boards[0]) }
    }

    private fun words(text: String) = text.split(' ').filter { it.isNotEmpty() }

    /**
     * The languages of a new installation: the ones the phone is set to, and English. [phone] is the phone's
     * language codes, the first one first.
     */
    fun defaults(phone: List<String>): String {
        // the codes older Android writes, and the variants that share one keyboard
        val known = phone.map {
            when (it) { "iw" -> "he"; "in" -> "id"; "nb", "nn" -> "no"; "fil" -> "tl"; else -> it }
        }.filter { it in byCode }.distinct()
        return chosen((known.take(3) + "en").joinToString(",")).joinToString(",") { it.code }
    }

    /** what closes a sentence, for the double space; empty where none is written */
    fun stop(code: String) = when (code) {
        "hi", "ne", "bn", "as", "or", "pa" -> "।"
        "hy" -> "։"
        "am" -> "።"
        "my" -> "။"
        "km" -> "។"
        "ur" -> "۔"
        "th", "lo" -> ""
        else -> "."
    }

    /** whether words are parted by spaces: without them there is no telling where a word ends */
    fun spaced(code: String) = code != "th" && code != "lo" && code != "km" && code != "my"

    private fun row(keys: String, hints: String, vararg extra: Pair<String, String>): List<Key> {
        val hint = hints.split(' ')
        val more = extra.toMap()
        return keys.split(' ').mapIndexed { i, k ->
            val h = hint.getOrElse(i) { "" }
            Key(k, hint = h, more = more[k]?.split(' ') ?: if (h.isEmpty()) emptyList() else listOf(h))
        }
    }

    private fun delete(weight: Float) = Key("delete", Act.DELETE, weight)

    private fun arabicScript(board: Board) = board.code in setOf("fa", "ar", "ur", "ps")

    /** the signs a script has of its own, behind a long press of the period */
    private fun stops(code: String) = when (code) {
        "hy" -> "։ ՞ ՝"
        "am" -> "። ፣ ፤"
        "hi", "mr", "ne", "bn", "as", "or", "pa" -> "। ॥"
        "km" -> "។ ៕"
        "my" -> "။ ၊"
        "el" -> "· ;"
        "es", "ca", "gl" -> "¿ ¡"
        "ur" -> "۔"
        else -> ""
    }

    private fun bottom(board: Board): List<Key> {
        val arabic = arabicScript(board)
        val signs = if (arabic) listOf("،", "؟", "!", ":", "؛", "\u0640") else listOf(",", "?", "!", ":", ";")
        return listOf(
            Key("123", Act.SYMBOLS),
            Key("emoji", Act.EMOJI),
            Key(if (arabic) "،" else ",", hint = MIC_HINT),
            Key(board.name, Act.SPACE, 4.5f),
            Key(".", hint = if (arabic) "؟!،" else ",!?", more = words(stops(board.code)) + signs),
            Key("enter", Act.ENTER, 1.5f),
        )
    }

    private val ACCENTS = mapOf(
        "a" to "à á â ä ã å æ ə", "c" to "ç ć č", "d" to "ď", "e" to "é è ê ë ə", "g" to "ğ", "i" to "í ì î ï ı",
        "l" to "ł", "n" to "ñ ń", "o" to "ó ò ô ö õ ø œ", "r" to "ř", "s" to "ß ś š ş", "t" to "ť",
        "u" to "ú ù û ü", "y" to "ý ÿ", "z" to "ž ź ż",
    )

    /**
     * Three rows of letters: digits over the first, signs over the second and third. [own] are a language's
     * own letters, first on the long press.
     */
    private fun letters(first: String, second: String, third: String, own: Map<String, String> = emptyMap()): List<List<Key>> {
        fun cells(keys: String, hints: String): List<Key> {
            val hint = hints.split(' ')
            return keys.split(' ').mapIndexed { i, k ->
                val h = hint.getOrElse(i) { "" }
                val extra = (words(own[k].orEmpty()) + words(ACCENTS[k].orEmpty())).distinct()
                Key(k, hint = h, more = (listOf(h) + extra).filter { it.isNotEmpty() && it != k })
            }
        }
        val bottomRow = cells(third, "_ $ \" ' : ; /")
        // ten letters and two half-width neighbours would not fit: shift and delete give up their extra half
        val side = if (bottomRow.size > 9) 1f else 1.5f
        return listOf(
            cells(first, "1 2 3 4 5 6 7 8 9 0"),
            cells(second, "@ # & * - + = ( )"),
            listOf(Key("shift", Act.SHIFT, side)) + bottomRow + delete(side),
        )
    }

    private fun qwerty(own: Map<String, String> = emptyMap()) =
        letters("q w e r t y u i o p", "a s d f g h j k l", "z x c v b n m", own)

    private fun qwertz(own: Map<String, String> = emptyMap()) =
        letters("q w e r t z u i o p", "a s d f g h j k l", "y x c v b n m", own)

    private const val RU1 = "й ц у к е н г ш щ з х"
    private const val RU2 = "ф ы в а п р о л д ж э"
    private const val RU3 = "я ч с м и т ь б ю"

    private fun russian(own: Map<String, String> = emptyMap()) =
        letters(RU1, RU2, RU3, mapOf("е" to "ё", "ь" to "ъ") + own)

    /**
     * Rows of a script without capitals: what each key writes, and under shift ("_" for nothing). Shift and
     * delete stand on the last row; digits are behind a long press of the first.
     */
    private fun layered(vararg rows: Pair<String, String>, own: Map<String, String> = emptyMap()): List<List<Key>> {
        val shifts = rows.any { pair -> words(pair.second).any { it != "_" } }
        return rows.mapIndexed { r, (plain, shifted) ->
            val over = words(shifted)
            val letters = words(plain)
            // a script with few letters in a row gives each a wider key
            val wide = if (r < rows.lastIndex && letters.size < 9) 9.5f / letters.size else 1f
            val cells = letters.mapIndexed { i, k ->
                val up = over.getOrNull(i)?.takeIf { it != "_" }.orEmpty()
                val digit = if (r == 0 && i < 10) listOf(((i + 1) % 10).toString()) else emptyList()
                Key(k, weight = wide, hint = up, up = up,
                    more = listOfNotNull(up.ifEmpty { null }) + words(own[k].orEmpty()) + words(own[up].orEmpty()) + digit)
            }
            if (r < rows.lastIndex) cells
            else if (!shifts) cells + delete(1f)
            else {
                val side = if (cells.size > 9) 1f else 1.5f
                listOf(Key("shift", Act.SHIFT, side)) + cells + delete(side)
            }
        }
    }

    // InScript, the layout India's scripts share: their Unicode blocks are laid out alike, so one table serves all
    private val INSCRIPT = listOf(
        "ौ ै ा ी ू ब ह ग द ज ड" to "औ ऐ आ ई ऊ भ ङ घ ध झ ढ",
        "ो े ् ि ु प र क त च ट" to "ओ ए अ इ उ फ ऱ ख थ छ ठ",
        "ं म न व ल स य ृ ़" to "ँ ण ऩ ऴ ळ श ष ऋ ञ",
    )

    // the south has a short e and a short o besides the long ones: they take the places of the vocalic r's sign
    // and the dot under, which those scripts hardly use
    private val SOUTH = "ॆ ं म न व ल स य ॊ ृ" to "ऎ ँ ण ऩ ऴ ळ श ष ऒ ञ"

    /** the same sound in the script whose block starts at [base], or "_" where that script has no such letter */
    private fun moved(keys: String, base: Int) = words(keys).joinToString(" ") { k ->
        val c = (k[0].code - 0x0900 + base).toChar()
        if (Character.getType(c) == Character.UNASSIGNED.toInt()) "_" else c.toString()
    }

    private fun indic(base: Int, own: Map<String, String> = emptyMap(), south: Boolean = false): List<List<Key>> {
        // signs without a key of their own go behind a long press: the breath and the dot under, the borrowed vowels
        val extra = mapOf("ं" to "ः ़", "े" to "ॅ ऍ", "ो" to "ॉ ऑ", "ृ" to "ऋ").entries.mapNotNull { (at, more) ->
            val key = moved(at, base)
            val found = words(moved(more, base)).filter { it != "_" }
            if (key == "_" || found.isEmpty()) null
            else key to (words(own[key].orEmpty()) + found).distinct().joinToString(" ")
        }
        val rows = if (south) INSCRIPT.take(2) + SOUTH else INSCRIPT
        val pairs = rows.map { (plain, shifted) ->
            val low = words(moved(plain, base))
            val high = words(moved(shifted, base))
            // a key the script lacks goes; one it only has under shift comes down
            val kept = low.indices.mapNotNull { i ->
                when {
                    low[i] != "_" -> low[i] to high[i]
                    high[i] != "_" -> high[i] to "_"
                    else -> null
                }
            }
            kept.joinToString(" ") { it.first } to kept.joinToString(" ") { it.second }
        }
        return layered(*pairs.toTypedArray(), own = own + extra)
    }

    private fun devanagari() = indic(0x0900, mapOf(
        "क" to "क़ क्ष", "त" to "त्र", "ज" to "ज़ ज्ञ", "ग" to "ग़", "ड" to "ड़ ढ़", "प" to "फ़", "स" to "श्र",
        "ा" to "ऑ ॲ", "ं" to "ॐ",
    ))

    private fun amharic(): List<List<Key>> {
        // a consonant's seven vowel forms follow it in Unicode: they are its long press
        fun cells(keys: String) = words(keys).map { k ->
            Key(k, more = (1..7).map { (k[0].code + it).toChar() }
                .filter { Character.getType(it) != Character.UNASSIGNED.toInt() }.map { it.toString() })
        }
        // four consonants also have rounded forms, further on
        val rounded = mapOf("ቀ" to "ቈ ቊ ቋ ቌ ቍ", "ኀ" to "ኈ ኊ ኋ ኌ ኍ", "ከ" to "ኰ ኲ ኳ ኴ ኵ", "ገ" to "ጐ ጒ ጓ ጔ ጕ")
        fun round(keys: List<Key>) = keys.map { k ->
            val more = rounded[k.label] ?: return@map k
            Key(k.label, more = k.more + words(more))
        }
        return listOf(
            cells("ሀ ለ ሐ መ ሠ ረ ሰ ሸ ቀ"),
            cells("በ ቨ ተ ቸ ኀ ነ ኘ አ ከ"),
            cells("ኸ ወ ዐ ዘ ዠ የ ደ ጀ ገ"),
            cells("ጠ ጨ ጰ ጸ ፀ ፈ ፐ") + delete(2f),
        ).map(::round)
    }

    private fun persian(): List<List<Key>> = listOf(
        row("ص ق ف غ ع ه خ ح ج چ", "۱ض ۲ ۳ ۴ ۵ ۶ ۷ ۸ ۹ ۰", "ص" to "ض ۱", "ه" to "۶ ة ۀ"),
        row("ش س ی ب ل ا ت ن م ک", "@ _ / ( ) آ ث - + &", "ی" to "/ ئ ي ى", "ا" to "آ أ إ", "ک" to "& ك"),
        listOf(
            Key("zwnj", hint = "؛", more = listOf("؛"), out = "\u200c"),
            Key("\u0650", hint = "\u064f",
                more = listOf("\u064f", "\u064e", "\u0651", "\u064b", "\u064c", "\u064d", "\u0652", "\u0654")),
        ) + row("ط ز ر ذ د و گ", "ظ ژ « » $ ء پ", "و" to "ء ؤ") + delete(1f),
    )

    private fun arabic(): List<List<Key>> = listOf(
        row("ض ص ث ق ف غ ع ه خ ح ج", "١ ٢ ٣ ٤ ٥ ٦ ٧ ٨ ٩ ٠", "ه" to "٨ ة", "ف" to "٥ ڤ", "ج" to "چ"),
        row("ش س ي ب ل ا ت ن م ك ط", "", "ي" to "ئ ى", "ب" to "پ", "ا" to "أ إ آ", "ك" to "گ"),
        row("ذ ء ؤ ر ى ة و ز ظ د", "", "ء" to "\u064e \u0650 \u064f \u0651 \u0652 \u064b \u064c \u064d", "ز" to "ژ") + delete(1f),
    )

    private fun urdu(): List<List<Key>> = listOf(
        row("ق و ع ر ت ے ء ی ہ پ", "۱ ۲ ۳ ۴ ۵ ۶ ۷ ۸ ۹ ۰", "و" to "ؤ ۲", "ر" to "ڑ ۴", "ت" to "ٹ ۵",
            "ے" to "ۓ ۶", "ی" to "ئ ي ۸", "ہ" to "ھ ۃ ۹", "ء" to "۷ \u064e \u0650 \u064f \u0651 \u0652 \u064b \u064c \u064d \u0653 \u0670"),
        row("ا س د ف گ ح ج ک ل", "", "ا" to "آ أ إ", "س" to "ص", "د" to "ڈ", "گ" to "غ", "ح" to "ھ", "ج" to "ض",
            "ک" to "خ"),
        row("ز ش چ ط ب ن م", "", "ز" to "ذ ض ظ", "ش" to "ژ", "چ" to "ث", "ط" to "ظ", "ن" to "ں") + delete(2f),
    )

    private fun pashto(): List<List<Key>> = listOf(
        row("ض ص ث ق ف غ ع ه خ ح ج چ", "۱ ۲ ۳ ۴ ۵ ۶ ۷ ۸ ۹ ۰", "ه" to "۸ ۀ", "ج" to "ځ", "چ" to "څ"),
        row("ش س ی ب ل ا ت ن م ک ګ", "", "ش" to "ښ", "ی" to "ې ۍ ئ ي", "ا" to "آ أ", "ت" to "ټ", "ن" to "ڼ"),
        row("ظ ط ز ر ذ د و پ", "", "ظ" to "\u064e \u0650 \u064f \u0651 \u0652 \u0659", "ز" to "ژ ږ", "ر" to "ړ", "د" to "ډ", "و" to "ؤ") + delete(1f),
    )

    private fun letterRows(code: String): List<List<Key>> = when (code) {
        "fa" -> persian()
        "ar" -> arabic()
        "ur" -> urdu()
        "ps" -> pashto()
        "az" -> letters("q ü e r t y u i o p ö ğ", "a s d f g h j k l ı ə", "z x c v b n m ç ş", mapOf("ü" to "w"))
        "tr" -> letters("q w e r t y u ı o p ğ ü", "a s d f g h j k l ş i", "z x c v b n m ö ç")
        "de" -> letters("q w e r t z u i o p ü", "a s d f g h j k l ö ä", "y x c v b n m")
        "fr" -> letters("a z e r t y u i o p", "q s d f g h j k l m", "w x c v b n '")
        "es", "gl" -> letters("q w e r t y u i o p", "a s d f g h j k l ñ", "z x c v b n m")
        "pt" -> letters("q w e r t y u i o p", "a s d f g h j k l ç", "z x c v b n m")
        "ca" -> letters("q w e r t y u i o p", "a s d f g h j k l ç", "z x c v b n m", mapOf("l" to "ŀ"))
        "af" -> qwerty(mapOf("e" to "é è ê ë", "i" to "î ï", "o" to "ô ö", "u" to "û ü", "n" to "ŉ"))
        "cy" -> qwerty(mapOf("w" to "ŵ ẃ ẁ ẅ", "y" to "ŷ ý ỳ", "a" to "â", "e" to "ê", "i" to "î", "o" to "ô", "u" to "û"))
        "pl" -> qwerty(mapOf("a" to "ą", "c" to "ć", "e" to "ę", "l" to "ł", "n" to "ń", "o" to "ó", "s" to "ś", "z" to "ż ź"))
        "lt" -> qwerty(mapOf("a" to "ą", "c" to "č", "e" to "ę ė", "i" to "į", "s" to "š", "u" to "ų ū", "z" to "ž"))
        "lv" -> qwerty(mapOf("a" to "ā", "c" to "č", "e" to "ē", "g" to "ģ", "i" to "ī", "k" to "ķ", "l" to "ļ",
            "n" to "ņ", "s" to "š", "u" to "ū", "z" to "ž"))
        // tones are typed the Telex way (see Composer); the long press has every letter with its plain forms
        "vi" -> qwerty(mapOf("a" to "á à ả ã ạ ă â", "d" to "đ", "e" to "é è ẻ ẽ ẹ ê", "i" to "í ì ỉ ĩ ị",
            "o" to "ó ò ỏ õ ọ ô ơ", "u" to "ú ù ủ ũ ụ ư", "y" to "ý ỳ ỷ ỹ ỵ"))
        "uz" -> letters("q w e r t y u i o p", "a s d f g h j k l", "z x c v b n m ʻ", mapOf("o" to "oʻ", "g" to "gʻ"))
        "cs" -> qwertz(mapOf("a" to "á", "c" to "č", "d" to "ď", "e" to "ě é", "i" to "í", "n" to "ň", "o" to "ó",
            "r" to "ř", "s" to "š", "t" to "ť", "u" to "ů ú", "y" to "ý", "z" to "ž"))
        "sk" -> qwertz(mapOf("a" to "á ä", "c" to "č", "d" to "ď", "e" to "é", "i" to "í", "l" to "ľ ĺ", "n" to "ň",
            "o" to "ô ó", "r" to "ŕ", "s" to "š", "t" to "ť", "u" to "ú", "y" to "ý", "z" to "ž"))
        "sl" -> qwertz(mapOf("c" to "č", "s" to "š", "z" to "ž"))
        "hr", "bs" -> letters("q w e r t z u i o p š đ", "a s d f g h j k l č ć", "y x c v b n m ž")
        "sq" -> letters("q w e r t z u i o p ç", "a s d f g h j k l ë", "y x c v b n m")
        "hu" -> letters("q w e r t z u i o p ő ú", "a s d f g h j k l é á ű", "í y x c v b n m",
            mapOf("o" to "ö ó", "u" to "ü", "i" to "í"))
        "ro" -> letters("q w e r t y u i o p ă î", "a s d f g h j k l ș ț", "z x c v b n m", mapOf("a" to "â ă"))
        "sv", "fi" -> letters("q w e r t y u i o p å", "a s d f g h j k l ö ä", "z x c v b n m")
        "da" -> letters("q w e r t y u i o p å", "a s d f g h j k l æ ø", "z x c v b n m")
        "no" -> letters("q w e r t y u i o p å", "a s d f g h j k l ø æ", "z x c v b n m")
        "is" -> letters("q w e r t y u i o p ð", "a s d f g h j k l æ ö", "z x c v b n m þ")
        "et" -> letters("q w e r t y u i o p ü õ", "a s d f g h j k l ö ä", "z x c v b n m", mapOf("s" to "š", "z" to "ž"))
        "mt" -> letters("q w e r t y u i o p ġ ħ", "a s d f g h j k l", "ż z x c v b n m", mapOf("c" to "ċ"))
        "ku" -> letters("q w e r t y u i o p", "a s d f g h j k l ş", "z x c v b n m ç", mapOf("e" to "ê", "i" to "î", "u" to "û"))
        "tk" -> letters("ä w e r t y u i o p ň ö", "a s d f g h j k l ş", "z ü ç ý b n m ž",
            mapOf("ä" to "q", "ü" to "x", "ç" to "c", "ý" to "v"))
        "ru" -> russian()
        "uk" -> letters("й ц у к е н г ш щ з х ї", "ф і в а п р о л д ж є", RU3, mapOf("г" to "ґ", "є" to "'", "ь" to "'"))
        "be" -> letters("й ц у к е н г ш ў з х", RU2, "я ч с м і т ь б ю", mapOf("е" to "ё", "ь" to "'"))
        "bg" -> letters("я в е р т ъ у и о п ч", "а с д ф г х й к л ш щ", "з ь ц ж б н м ю", mapOf("и" to "ѝ"))
        "sr" -> letters("љ њ е р т з у и о п ш", "а с д ф г х ј к л ч ћ", "џ ц в б н м ђ ж")
        "mk" -> letters("љ њ е р т ѕ у и о п ш", "а с д ф г х ј к л ч ќ", "з џ ц в б н м ѓ ж")
        "kk" -> russian(mapOf("у" to "ү ұ", "к" to "қ", "н" to "ң", "г" to "ғ", "а" to "ә", "и" to "і", "о" to "ө",
            "х" to "һ", "ы" to "і"))
        "ky" -> russian(mapOf("у" to "ү", "н" to "ң", "о" to "ө"))
        "tg" -> russian(mapOf("г" to "ғ", "и" to "ӣ", "к" to "қ", "у" to "ӯ", "х" to "ҳ", "ч" to "ҷ"))
        "tt" -> russian(mapOf("а" to "ә", "о" to "ө", "у" to "ү", "ж" to "җ", "н" to "ң", "х" to "һ"))
        "ba" -> russian(mapOf("а" to "ә", "о" to "ө", "у" to "ү", "г" to "ғ", "к" to "ҡ", "з" to "ҙ", "с" to "ҫ",
            "н" to "ң", "х" to "һ"))
        "mn" -> letters("ф ц у ж э н г ш ү з к ъ", "й ы б ө а х р о л д п е", "я ч с м и т ь в ю",
            mapOf("е" to "ё", "ь" to "щ"))
        "el" -> letters("ς ε ρ τ υ θ ι ο π", "α σ δ φ γ η ξ κ λ", "ζ χ ψ ω β ν μ",
            mapOf("α" to "ά", "ε" to "έ", "η" to "ή", "ι" to "ί ϊ ΐ", "ο" to "ό", "υ" to "ύ ϋ ΰ", "ω" to "ώ"))
        "hy" -> listOf(
            row("է թ փ ձ ջ ր չ ճ ժ", "1 2 3 4 5 6 7 8 9"),
            row("ք ո ե ռ տ ը ւ ի օ պ", "", "ե" to "և"),
            row("ա ս դ ֆ գ հ յ կ լ խ", ""),
            listOf(Key("shift", Act.SHIFT, 1.5f)) + row("զ ղ ց վ բ ն մ շ ծ", "") + delete(1.5f),
        )
        "ka" -> layered(
            "ქ წ ე რ ტ ყ უ ი ო პ" to "_ ჭ _ ღ თ _ _ _ _ _",
            "ა ს დ ფ გ ჰ ჯ კ ლ" to "_ შ _ _ _ _ ჟ _ _",
            "ზ ხ ც ვ ბ ნ მ" to "ძ _ ჩ _ _ _ _",
        )
        "he" -> layered(
            "' ק ר א ט ו ן ם פ" to "",
            "ש ד ג כ ע י ח ל ך ף" to "",
            "ז ס ב ה נ מ צ ת ץ" to "",
            own = mapOf("'" to "׳ ״ \""),
        )
        "ko" -> layered(
            "ㅂ ㅈ ㄷ ㄱ ㅅ ㅛ ㅕ ㅑ ㅐ ㅔ" to "ㅃ ㅉ ㄸ ㄲ ㅆ _ _ _ ㅒ ㅖ",
            "ㅁ ㄴ ㅇ ㄹ ㅎ ㅗ ㅓ ㅏ ㅣ" to "",
            "ㅋ ㅌ ㅊ ㅍ ㅠ ㅜ ㅡ" to "",
        )
        "th" -> layered(
            "ภ ถ ุ ึ ค ต จ ข ช ๆ ฝ" to "๑ ๒ ๓ ๔ ู ฿ ๕ ๖ ๗ ๘ ๙",
            "ไ ำ พ ะ ั ี ร น ย บ ล ฃ" to "๐ ฎ ฑ ธ ํ ๊ ณ ฯ ญ ฐ ฅ ๏",
            "ฟ ห ก ด เ ้ ่ า ส ว ง" to "ฤ ฆ ฏ โ ฌ ็ ๋ ษ ศ ซ ฯ",
            "ผ ป แ อ ิ ื ท ม ใ" to "ฉ ฮ ฺ ์ ฒ ฬ ฦ _ _",
            own = mapOf("ภ" to "ๅ", "ใ" to "ฝ"),
        )
        "lo" -> layered(
            "ຢ ຟ ໂ ຖ ຸ ູ ຄ ຕ ຈ ຂ ຊ" to "໑ ໒ ໓ ໔ ໌ ຼ ໕ ໖ ໗ ໘ ໙",
            "ົ ໄ ຳ ພ ະ ິ ີ ຮ ນ ຍ ບ ລ" to "໐ ໍ _ _ _ _ _ ຣ ໜ ຽ ໝ _",
            "ັ ຫ ກ ດ ເ ້ ່ າ ສ ວ ງ" to "_ _ _ _ _ ໊ ໋ _ ຯ ໆ _",
            "ຜ ປ ແ ອ ຶ ື ທ ມ ໃ" to "",
            own = mapOf("ໃ" to "ຝ"),
        )
        "km" -> layered(
            "ឆ ឹ េ រ ត យ ុ ិ ោ ផ ៀ" to "ឈ ឺ ែ ឬ ទ ួ ូ ី ៅ ភ ឿ",
            "ា ស ដ ថ ង ហ ្ ក ល ើ ់" to "ាំ ៃ ឌ ធ អ ះ ញ គ ឡ ោះ ៉",
            "ឋ ខ ច វ ប ន ម ុំ ។" to "ឍ ឃ ជ េះ ព ណ ំ ុះ ៕",
            own = mapOf("ិ" to "ឥ", "ី" to "ឦ", "ុ" to "ឧ ឩ ឪ", "េ" to "ឯ ឰ", "ោ" to "ឱ ឳ", "រ" to "ឫ",
                "ល" to "ឭ ឮ", "់" to "៏ ័ ៌ ៎ ៊ ៗ"),
        )
        "my" -> layered(
            "ဆ တ န မ အ ပ က င သ စ ဟ" to "ဈ ဝ ဣ ၎ ဤ ၌ ဥ ၍ ဿ ဏ ဩ",
            "ေ ျ ိ ် ါ ့ ြ ု ူ း ရ" to "ဗ ှ ီ ္ ွ ံ ဲ ဒ ဓ ဂ ဋ",
            "ဖ ထ ခ လ ဘ ည ာ ယ ။" to "ဇ ဌ ဃ ဠ ဍ ဉ ဎ ဦ ၊",
        )
        "si" -> layered(
            "ා ි ී ු ූ ෙ ේ ො ෝ ්" to "ආ ඉ ඊ උ ඌ එ ඒ ඔ ඕ අ",
            "ක ග ච ජ ට ඩ ත ද න ප" to "ඛ ඝ ඡ ඣ ඨ ඪ ථ ධ ණ ඵ",
            "බ ම ය ර ල ව ස හ ළ" to "භ ඹ ඥ ඦ ඬ ඳ ෂ ශ ෆ",
            "ැ ෑ ෘ ං ඞ ඤ ඟ" to "ඇ ඈ ඍ ඃ ෛ ඓ ෞ",
            own = mapOf("ැ" to "ඖ"),
        )
        "am" -> amharic()
        "hi", "mr", "ne" -> devanagari()
        "bn" -> indic(0x0980, mapOf("ত" to "ৎ", "ড" to "ড়", "য" to "য়"))
        "as" -> indic(0x0980, mapOf("ত" to "ৎ", "ড" to "ড়", "য" to "য়", "র" to "ৰ", "ব" to "ৱ"))
        "pa" -> indic(0x0A00, mapOf("ਂ" to "ੰ ੱ", "ਡ" to "ੜ", "ਸ" to "ਸ਼", "ਜ" to "ਜ਼", "ਗ" to "ਗ਼", "ਕ" to "ਖ਼",
            "ੁ" to "ੳ", "ਿ" to "ੲ"))
        "gu" -> indic(0x0A80)
        "or" -> indic(0x0B00, mapOf("ଡ" to "ଡ଼", "ଯ" to "ୟ", "ବ" to "ୱ"))
        "ta" -> indic(0x0B80, mapOf("ஜ" to "க்ஷ ஸ்ரீ"), south = true)
        "te" -> indic(0x0C00, south = true)
        "kn" -> indic(0x0C80, south = true)
        "ml" -> indic(0x0D00, mapOf("ണ" to "ൺ", "ന" to "ൻ", "ര" to "ർ", "ല" to "ൽ", "ള" to "ൾ", "ക" to "ൿ"), south = true)
        else -> qwerty()
    }

    /** The rows of a language, with the bottom row. */
    fun rows(board: Board): List<List<Key>> = letterRows(board.code) + listOf(bottom(board))

    fun symbols(page: Int, board: Board): List<List<Key>> {
        val arabic = arabicScript(board)
        val question = if (arabic) "؟" else "?"
        val semicolon = if (arabic) "؛" else ";"
        val comma = if (arabic) "،" else ","
        if (page == 0) return listOf(
            row("1 2 3 4 5 6 7 8 9 0", ""),
            row("@ # $ & _ - ( ) = %", ""),
            listOf(Key("{&=", Act.PAGE)) + row("\" * ' : / ! $question +", "") + delete(1f),
            listOf(Key(board.abc, Act.SYMBOLS, 1.25f), Key(comma, weight = 1.25f), Key("space", Act.SPACE, 5f),
                Key(".", weight = 1.25f), Key("enter", Act.ENTER, 1.25f)),
        )
        fun wide(keys: String) = keys.split(' ').let { all ->
            all.mapIndexed { i, k -> Key(k, weight = if (i == 0 || i == all.lastIndex) 1.5f else 1f) }
        }
        return listOf(
            wide("£ € ¥ ¢ © ® ™ ~ ¿"),
            listOf(Key("⇥", weight = 1.5f, out = "\t")) + row("[ ] { } < > ^", "") + Key("¡", weight = 1.5f),
            listOf(Key("123", Act.PAGE, 1.5f)) + row("` $semicolon ÷ \\ | ¦ ¬", "") + delete(1.5f),
            listOf(Key(board.abc, Act.SYMBOLS, 1.25f), Key("space", Act.SPACE, 3.5f)) + row("× § ¶ °", "") +
                Key("enter", Act.ENTER, 1.25f),
        )
    }

    fun digits(board: Board): List<Key> = row(when (board.code) {
        "fa", "ur", "ps" -> "۱ ۲ ۳ ۴ ۵ ۶ ۷ ۸ ۹ ۰"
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
