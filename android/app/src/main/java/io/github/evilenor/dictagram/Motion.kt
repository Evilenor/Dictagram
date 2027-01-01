package io.github.evilenor.dictagram

import android.content.Context
import android.provider.Settings
import android.view.View
import android.view.animation.DecelerateInterpolator

/** The little of animation the app needs, without a library. */
object Motion {
    /** false when the phone's own animations are off (accessibility, developer options) or ours are */
    fun on(context: Context) = Models.prefs(context).getBoolean("animations", true) &&
        Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) > 0f

    /** 0..1: quick at the start, soft at the end */
    fun out(t: Float): Float {
        val u = 1f - t.coerceIn(0f, 1f)
        return 1f - u * u * u
    }

    /** 0..1, going a little past the end and settling */
    fun pop(t: Float): Float {
        val u = t.coerceIn(0f, 1f) - 1f
        return 1f + u * u * (2.7f * u + 1.7f)
    }

    fun mix(from: Int, to: Int, t: Float): Int {
        if (t <= 0f) return from
        if (t >= 1f) return to
        var color = 0
        for (at in 0..24 step 8) {
            val a = from ushr at and 0xFF
            val b = to ushr at and 0xFF
            color = color or ((a + (b - a) * t).toInt() shl at)
        }
        return color
    }

    /** What can be tapped gives way under the finger and springs back: one feel for the whole app. */
    fun press(view: View, to: Float = 0.94f) {
        if (!on(view.context)) return
        fun size(at: Float, ms: Long) = android.animation.ObjectAnimator.ofPropertyValuesHolder(view,
            android.animation.PropertyValuesHolder.ofFloat(View.SCALE_X, at),
            android.animation.PropertyValuesHolder.ofFloat(View.SCALE_Y, at)).setDuration(ms)
        view.stateListAnimator = android.animation.StateListAnimator().apply {
            addState(intArrayOf(android.R.attr.state_pressed), size(to, 90))
            addState(intArrayOf(), size(1f, 280).apply {
                interpolator = android.view.animation.OvershootInterpolator(2.4f)
            })
        }
    }

    /** A panel rises into place. Runs on the render thread, so it stays smooth on a busy phone. */
    fun enter(view: View, from: Float) {
        view.animate().cancel()
        val on = on(view.context)
        view.alpha = if (on) 0f else 1f
        view.translationY = if (on) from else 0f
        if (on) view.animate().alpha(1f).translationY(0f).setDuration(180)
            .setInterpolator(DecelerateInterpolator(2f)).start()
    }
}
