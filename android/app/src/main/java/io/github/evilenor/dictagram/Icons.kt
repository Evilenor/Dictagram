package io.github.evilenor.dictagram

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF

/** Thin line icons drawn in code (no image files). Coordinates are on a 24 x 24 grid. */
class Icons {
    companion object {
        const val WEIGHT = 1.85f
    }

    /** how much of the lines is there yet: an icon can draw itself in */
    var drawn = 1f
    /** the lines' width, on the 24 grid */
    var weight = WEIGHT
    private val path = Path()
    private val oval = RectF()
    private val pen = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }

    private fun line(vararg p: Float) {
        path.moveTo(p[0], p[1])
        for (i in 2 until p.size step 2) path.lineTo(p[i], p[i + 1])
    }

    private fun circle(x: Float, y: Float, r: Float) = path.addCircle(x, y, r, Path.Direction.CW)

    private fun box(l: Float, t: Float, r: Float, b: Float, round: Float) {
        oval.set(l, t, r, b)
        path.addRoundRect(oval, round, round, Path.Direction.CW)
    }

    fun draw(c: Canvas, name: String, x: Float, y: Float, size: Float, color: Int, filled: Boolean = false, soft: Boolean = false) {
        path.reset()
        when (name) {
            "shift", "lock" -> {
                line(12f, 3f, 21f, 12f, 16f, 12f, 16f, 18f, 8f, 18f, 8f, 12f, 3f, 12f)
                path.close()
                if (name == "lock") line(8f, 22f, 16f, 22f)
            }
            "delete" -> {
                line(3f, 5f, 16f, 5f, 22f, 12f, 16f, 19f, 3f, 19f)
                path.close()
                line(8f, 9f, 14f, 15f)
                line(14f, 9f, 8f, 15f)
            }
            "enter" -> { line(20f, 5f, 20f, 13f, 5f, 13f); line(10f, 8f, 5f, 13f, 10f, 18f) }
            "go" -> { line(4f, 12f, 19f, 12f); line(13f, 6f, 19f, 12f, 13f, 18f) }
            "done" -> line(4f, 13f, 10f, 18f, 20f, 6f)
            "send" -> { line(3f, 4f, 22f, 12f, 3f, 20f, 6f, 12f); path.close(); line(6f, 12f, 13f, 12f) }
            "search" -> { circle(10f, 10f, 6.5f); line(15f, 15f, 21f, 21f) }
            "emoji" -> {
                circle(12f, 12f, 9.5f)
                oval.set(7f, 8f, 17f, 17f)
                path.addArc(oval, 30f, 120f)
                circle(8.8f, 9.5f, 0.6f)
                circle(15.2f, 9.5f, 0.6f)
            }
            "mic" -> {
                box(9f, 2.5f, 15f, 14.5f, 3f)
                oval.set(6f, 7f, 18f, 18.5f)
                path.addArc(oval, 20f, 140f)
                line(12f, 18.5f, 12f, 21.5f)
                // the voice on both sides: the family's wave
                line(3.5f, 9.5f, 3.5f, 12.5f)
                line(20.5f, 9.5f, 20.5f, 12.5f)
            }
            "clipboard" -> {
                box(5f, 4.5f, 19f, 21.5f, 4f)
                box(8.8f, 2.5f, 15.2f, 6.5f, 2f)
                line(9f, 12f, 15f, 12f)
                line(9f, 16f, 13f, 16f)
            }
            // ---- the kinds of emoji ----
            "person" -> {
                circle(12f, 7.8f, 4f)
                path.moveTo(4.5f, 20.5f)
                path.cubicTo(5f, 12.5f, 19f, 12.5f, 19.5f, 20.5f)
            }
            "paw" -> {
                circle(5.2f, 11f, 1.8f)
                circle(9f, 6f, 1.9f)
                circle(15f, 6f, 1.9f)
                circle(18.8f, 11f, 1.8f)
                path.moveTo(12f, 11.5f)
                path.cubicTo(8.5f, 11.5f, 5.5f, 17f, 7.8f, 19.3f)
                path.cubicTo(9.3f, 20.6f, 10.6f, 19f, 12f, 19f)
                path.cubicTo(13.4f, 19f, 14.7f, 20.6f, 16.2f, 19.3f)
                path.cubicTo(18.5f, 17f, 15.5f, 11.5f, 12f, 11.5f)
                path.close()
            }
            "cup" -> {
                path.moveTo(4.5f, 9.5f)
                path.lineTo(16.5f, 9.5f)
                path.lineTo(16.5f, 14.5f)
                path.cubicTo(16.5f, 22.5f, 4.5f, 22.5f, 4.5f, 14.5f)
                path.close()
                oval.set(14f, 11f, 20.5f, 16.5f)
                path.addArc(oval, -75f, 160f)
                line(8.5f, 3f, 8.5f, 6f)
                line(12.5f, 3f, 12.5f, 6f)
            }
            "car" -> {
                line(3.5f, 17f, 3.5f, 12.5f, 6.5f, 6.5f, 17.5f, 6.5f, 20.5f, 12.5f, 20.5f, 17f)
                path.close()
                line(3.5f, 12.5f, 20.5f, 12.5f)
                line(6.5f, 17f, 6.5f, 19.5f)
                line(17.5f, 17f, 17.5f, 19.5f)
            }
            "trophy" -> {
                path.moveTo(7f, 3.5f)
                path.lineTo(17f, 3.5f)
                path.lineTo(17f, 8.5f)
                path.cubicTo(17f, 16.5f, 7f, 16.5f, 7f, 8.5f)
                path.close()
                path.moveTo(7f, 5.5f)
                path.cubicTo(2f, 5.5f, 3f, 11f, 7.5f, 11f)
                path.moveTo(17f, 5.5f)
                path.cubicTo(22f, 5.5f, 21f, 11f, 16.5f, 11f)
                line(12f, 14.5f, 12f, 20.5f)
                line(8f, 20.5f, 16f, 20.5f)
            }
            "bulb" -> {
                oval.set(5.5f, 2.5f, 18.5f, 15.5f)
                path.addArc(oval, 125f, 290f)
                line(8.3f, 14.3f, 9.5f, 17.5f, 14.5f, 17.5f, 15.7f, 14.3f)
                line(10f, 21f, 14f, 21f)
            }
            "flag" -> {
                line(5f, 21.5f, 5f, 4f)
                path.moveTo(5f, 4.5f)
                path.cubicTo(9f, 2f, 13f, 7.5f, 19f, 4.5f)
                path.lineTo(19f, 13f)
                path.cubicTo(13f, 16f, 9f, 10.5f, 5f, 13f)
            }
            // a pushpin: head, waist, plate and needle
            "pin" -> {
                line(8f, 3f, 16f, 3f, 14.5f, 5f, 14.5f, 10f, 17.5f, 14f, 6.5f, 14f, 9.5f, 10f, 9.5f, 5f)
                path.close()
                line(12f, 14f, 12f, 21f)
            }
            "translate" -> {
                line(3f, 5f, 13f, 5f)
                line(8f, 3f, 8f, 5f)
                line(11f, 5f, 9f, 10f, 4f, 14f)
                line(6f, 9f, 9f, 12f, 12f, 13.5f)
                line(12f, 21f, 16.5f, 10.5f, 21f, 21f)
                line(14f, 17.5f, 19f, 17.5f)
            }
            "globe" -> {
                circle(12f, 12f, 9.5f)
                oval.set(7.5f, 2.5f, 16.5f, 21.5f)
                path.addOval(oval, Path.Direction.CW)
                line(2.5f, 12f, 21.5f, 12f)
            }
            // two sliders: settings, told apart from the globe beside it at a glance
            "gear" -> {
                line(3.5f, 8f, 13f, 8f)
                circle(16f, 8f, 3f)
                line(19f, 8f, 20.5f, 8f)
                line(3.5f, 16f, 5f, 16f)
                circle(8f, 16f, 3f)
                line(11f, 16f, 20.5f, 16f)
            }
            // the half space of Persian: the space bar mark, split in two
            "zwnj" -> { line(3f, 11f, 3f, 16f, 9.5f, 16f); line(14.5f, 16f, 21f, 16f, 21f, 11f) }
            "up" -> line(6f, 15f, 12f, 9f, 18f, 15f)
            "down" -> line(6f, 9f, 12f, 15f, 18f, 9f)
            "left" -> line(15f, 6f, 9f, 12f, 15f, 18f)
            "right" -> line(9f, 6f, 15f, 12f, 9f, 18f)
            "keyboard" -> {
                box(2f, 5f, 22f, 19f, 5f)
                for (at in intArrayOf(6, 10, 14, 18)) line(at.toFloat(), 10f, at + 0.1f, 10f)
                line(8f, 14.5f, 16f, 14.5f)
            }
            // ---- what each setting of the keyboard is about ----
            "numbers" -> {
                line(3f, 9f, 5f, 7.5f, 5f, 16.5f)
                line(8.5f, 9f, 9.5f, 7.5f, 12f, 7.5f, 13f, 9f, 13f, 10.5f, 8.5f, 16.5f, 13f, 16.5f)
                line(16.5f, 7.5f, 20.5f, 7.5f, 18.3f, 11f, 20f, 11.4f, 21f, 13f, 21f, 14.8f, 19.6f, 16.5f, 16.5f, 16.5f)
            }
            "signs" -> { line(9.5f, 4f, 7.5f, 20f); line(16.5f, 4f, 14.5f, 20f); line(5f, 9f, 20f, 9f); line(4f, 15f, 19f, 15f) }
            "arrows" -> {
                line(9f, 6f, 12f, 3f, 15f, 6f)
                line(9f, 18f, 12f, 21f, 15f, 18f)
                line(6f, 9f, 3f, 12f, 6f, 15f)
                line(18f, 9f, 21f, 12f, 18f, 15f)
            }
            "height" -> { line(12f, 3f, 12f, 21f); line(8f, 7f, 12f, 3f, 16f, 7f); line(8f, 17f, 12f, 21f, 16f, 17f) }
            // a key and the letter that rises above it
            "popup" -> { box(5f, 2.5f, 19f, 11f, 2.5f); line(12f, 11f, 12f, 13.5f); box(7.5f, 13.5f, 16.5f, 21.5f, 2f) }
            "space" -> line(3f, 10f, 3f, 15f, 21f, 15f, 21f, 10f)
            // one stroke through the letters of a word
            "swipe" -> {
                circle(4f, 17f, 1.2f)
                path.moveTo(4f, 17f)
                path.cubicTo(6f, 5f, 12f, 3f, 12.5f, 11f)
                path.cubicTo(13f, 20f, 18f, 19f, 20.5f, 7f)
            }
            "file" -> {
                // a recording: the wave in a soft square
                box(3f, 3f, 21f, 21f, 6f)
                line(7.5f, 10.5f, 7.5f, 13.5f)
                line(10.5f, 7.5f, 10.5f, 16.5f)
                line(13.5f, 9.5f, 13.5f, 14.5f)
                line(16.5f, 11f, 16.5f, 13f)
            }
            "clock" -> { circle(12f, 12f, 9.5f); line(12f, 7f, 12f, 12f, 15.5f, 14f) }
            // ---- where to find the maker ----
            "code" -> {
                line(8f, 7f, 3f, 12f, 8f, 17f)
                line(16f, 7f, 21f, 12f, 16f, 17f)
                line(13.5f, 5f, 10.5f, 19f)
            }
            "at" -> {
                circle(12f, 12f, 4f)
                line(16f, 8f, 16f, 14f)
                oval.set(16f, 10.5f, 21.5f, 16f)
                path.addArc(oval, 0f, 180f)
                line(21.5f, 13.2f, 21.5f, 12f)
                oval.set(2.5f, 2.5f, 21.5f, 21.5f)
                path.addArc(oval, 0f, -300f)
            }
            "info" -> { circle(12f, 12f, 9.5f); line(12f, 11f, 12f, 16.5f); circle(12f, 7.8f, 0.6f) }
            "sound", "mute" -> {
                line(3f, 9.5f, 7f, 9.5f, 12f, 5f, 12f, 19f, 7f, 14.5f, 3f, 14.5f)
                path.close()
                if (name == "sound") {
                    oval.set(10f, 8f, 17f, 16f)
                    path.addArc(oval, -55f, 110f)
                    oval.set(9f, 4.5f, 21f, 19.5f)
                    path.addArc(oval, -55f, 110f)
                } else {
                    line(16f, 9f, 21f, 15f)
                    line(21f, 9f, 16f, 15f)
                }
            }
            "memory" -> {
                box(6f, 6f, 18f, 18f, 2f)
                for (at in intArrayOf(9, 15)) {
                    val p = at.toFloat()
                    line(p, 3f, p, 6f)
                    line(p, 18f, p, 21f)
                    line(3f, p, 6f, p)
                    line(18f, p, 21f, p)
                }
            }
            "text" -> { line(4f, 6f, 20f, 6f); line(4f, 11f, 20f, 11f); line(4f, 16f, 14f, 16f) }
            "star" -> {
                line(12f, 3f, 14.7f, 9f, 21f, 9.6f, 16.2f, 14f, 17.6f, 20.5f, 12f, 17f, 6.4f, 20.5f, 7.8f, 14f, 3f, 9.6f, 9.3f, 9f)
                path.close()
            }
            "trash" -> {
                line(4f, 7f, 20f, 7f)
                line(9f, 7f, 9f, 4f, 15f, 4f, 15f, 7f)
                line(6f, 7f, 7f, 21f, 17f, 21f, 18f, 7f)
                line(10f, 11f, 10f, 17f)
                line(14f, 11f, 14f, 17f)
            }
            "download" -> { line(12f, 3f, 12f, 15f); line(7f, 10f, 12f, 15f, 17f, 10f); line(4f, 20f, 20f, 20f) }
            "shield" -> {
                line(12f, 3f, 19.5f, 6f, 19.5f, 12f, 12f, 21f, 4.5f, 12f, 4.5f, 6f)
                path.close()
                line(9f, 11.5f, 11.3f, 14f, 15.5f, 9f)
            }
            "heart" -> {
                path.moveTo(12f, 20f)
                path.cubicTo(2f, 13.5f, 2.5f, 5f, 7.5f, 4.5f)
                path.cubicTo(10f, 4.3f, 11.5f, 5.8f, 12f, 7f)
                path.cubicTo(12.5f, 5.8f, 14f, 4.3f, 16.5f, 4.5f)
                path.cubicTo(21.5f, 5f, 22f, 13.5f, 12f, 20f)
                path.close()
            }
            "palette" -> {
                circle(12f, 12f, 9.5f)
                circle(8f, 9f, 1f)
                circle(13f, 7.5f, 1f)
                circle(17f, 11f, 1f)
                circle(8.5f, 15f, 1f)
            }
            "vibrate" -> { box(8f, 3f, 16f, 21f, 2f); line(3.5f, 8f, 3.5f, 16f); line(20.5f, 8f, 20.5f, 16f) }
            "words" -> {
                line(4f, 4f, 4f, 20f, 20f, 20f, 20f, 4f)
                path.close()
                line(8f, 9f, 16f, 9f)
                line(8f, 13f, 13f, 13f)
            }
            // ---- the History card's buttons ----
            "play" -> { line(8f, 5f, 19f, 12f, 8f, 19f); path.close() }
            "pause" -> { box(7f, 5f, 10f, 19f, 1f); box(14f, 5f, 17f, 19f, 1f) }
            "copy" -> {
                box(9f, 9f, 20f, 20f, 2.5f)
                line(6f, 15f, 4f, 15f, 4f, 4f, 15f, 4f, 15f, 6f)
            }
            // an arrow going round: write it out once more
            "again" -> {
                oval.set(4.5f, 4.5f, 19.5f, 19.5f)
                path.addArc(oval, -30f, 300f)
                line(19.6f, 3.8f, 19.1f, 8.8f, 14.1f, 8.4f)
            }
            "close" -> { line(6f, 6f, 18f, 18f); line(18f, 6f, 6f, 18f) }
            // pushed to the edge: the keys move to one side
            "onehand" -> {
                line(20.5f, 4.5f, 20.5f, 19.5f)
                line(3.5f, 12f, 16f, 12f)
                line(11.5f, 7.5f, 16f, 12f, 11.5f, 16.5f)
            }
            // the four corners of the screen: back to full width
            "float" -> { box(4f, 4f, 20f, 15f, 2f); line(9f, 20f, 15f, 20f) }
            "expand" -> {
                line(4f, 9f, 4f, 4f, 9f, 4f)
                line(15f, 4f, 20f, 4f, 20f, 9f)
                line(20f, 15f, 20f, 20f, 15f, 20f)
                line(9f, 20f, 4f, 20f, 4f, 15f)
            }
        }
        c.save()
        c.translate(x - size / 2, y - size / 2)
        c.scale(size / 24, size / 24)
        pen.color = color
        pen.strokeWidth = weight
        pen.style = if (filled) Paint.Style.FILL_AND_STROKE else Paint.Style.STROKE
        // the family mark: an icon's closed body lies softly under its lines
        val body = android.graphics.PathMeasure(path, false)
        if (soft && !filled && body.isClosed) {
            val under = Path()
            body.getSegment(0f, body.length, under, true)
            under.close()
            val solid = pen.alpha
            pen.style = Paint.Style.FILL
            pen.alpha = solid / 3
            c.drawPath(under, pen)
            pen.alpha = solid
            pen.style = Paint.Style.STROKE
        }
        var lines = path
        if (drawn < 1f) {
            lines = Path()
            val walk = android.graphics.PathMeasure(path, false)
            do walk.getSegment(0f, walk.length * drawn, lines, true) while (walk.nextContour())
        }
        c.drawPath(lines, pen)
        c.restore()
    }
}
