package io.github.evilenor.dictagram

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF

/** Thin line icons drawn in code (no image files). Coordinates are on a 24 x 24 grid. */
class Icons {
    private val TOOTH_ANGLE = doubleArrayOf(-15.0, -9.0, 9.0, 15.0)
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

    fun draw(c: Canvas, name: String, x: Float, y: Float, size: Float, color: Int, filled: Boolean = false) {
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
                box(9f, 2.5f, 15f, 14f, 3f)
                oval.set(5.5f, 5f, 18.5f, 18f)
                path.addArc(oval, 10f, 160f)
                line(12f, 18f, 12f, 22f)
            }
            "clipboard" -> {
                box(5f, 4f, 19f, 21.5f, 2f)
                box(9f, 2f, 15f, 6f, 1f)
                line(8.5f, 11f, 15.5f, 11f)
                line(8.5f, 15f, 15.5f, 15f)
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
            "gear" -> {
                circle(12f, 12f, 3f)
                // one outline with eight flat teeth: spokes on a ring read as a sun
                for (i in 0 until 32) {
                    val a = Math.toRadians(45.0 * (i / 4) + TOOTH_ANGLE[i % 4])
                    val r = if (i % 4 == 1 || i % 4 == 2) 10f else 7.6f
                    val px = 12f + r * Math.cos(a).toFloat()
                    val py = 12f + r * Math.sin(a).toFloat()
                    if (i == 0) path.moveTo(px, py) else path.lineTo(px, py)
                }
                path.close()
            }
            // the half space of Persian: a space bar mark split in the middle
            "zwnj" -> { line(5f, 11f, 5f, 16f, 19f, 16f, 19f, 11f); line(12f, 7f, 12f, 16f) }
            "up" -> line(6f, 15f, 12f, 9f, 18f, 15f)
            "down" -> line(6f, 9f, 12f, 15f, 18f, 9f)
            "left" -> line(15f, 6f, 9f, 12f, 15f, 18f)
            "right" -> line(9f, 6f, 15f, 12f, 9f, 18f)
        }
        c.save()
        c.translate(x - size / 2, y - size / 2)
        c.scale(size / 24, size / 24)
        pen.color = color
        pen.strokeWidth = 1.7f
        pen.style = if (filled) Paint.Style.FILL_AND_STROKE else Paint.Style.STROKE
        c.drawPath(path, pen)
        c.restore()
    }
}
