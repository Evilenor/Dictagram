package io.github.evilenor.dictagram

/**
 * Which chips start a line, when [widths] are laid side by side, [gap] apart, on lines [wide]. A last line of a
 * single chip takes its neighbour along, so that nothing looks left over.
 */
internal fun lineStarts(widths: List<Int>, wide: Int, gap: Int): List<Int> {
    val starts = ArrayList<Int>()
    var x = 0
    widths.forEachIndexed { i, width ->
        if (i == 0 || x + width > wide) {
            starts.add(i)
            x = 0
        }
        x += width + gap
    }
    val last = starts.size - 1
    // taken from a line of three or more, so that the line it leaves does not end up with one itself
    if (last > 0 && starts[last] == widths.size - 1 && starts[last] - starts[last - 1] > 2 &&
        widths[starts[last] - 1] + gap + widths.last() <= wide) starts[last]--
    return starts
}
