package io.github.evilenor.dictagram

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import android.view.Gravity
import android.view.View
import android.view.inputmethod.InputMethodManager
import android.widget.LinearLayout

private val VERBS = listOf("Turn on", "Choose keyboard", "Allow", "Choose a language")
private val SHORT = listOf("Turn on", "Choose", "Allow", "Get")
private val ICONS = listOf("gear", "keyboard", "mic", "download")

/**
 * One setup step. Only the next one carries a button, so what to press is never a guess. In the setup itself
 * the button is the width of the row; [small] puts a short one at the row's end.
 */
internal fun SettingsActivity.stepCard(page: LinearLayout, which: Int, step: Step, done: Boolean, next: Boolean,
    small: Boolean = false) {
    val end: View? = when {
        done -> ui.label("\u2713", 13f, -1, true).apply {
            gravity = Gravity.CENTER
            setWidth(ui.dp(22))
            setHeight(ui.dp(22))
            background = ui.shape(Palette.GREEN, 11)
            contentDescription = Tongue.tr("Done")
        }
        next && small -> ui.chip(SHORT[which]) { step.act() }.also { ui.paint(it, true) }
        else -> null
    }
    val card = ui.card(page, ICONS[which], step.title, step.hint, end)
    if (next && !small) {
        val button = ui.chip(VERBS[which]) { step.act() }
        ui.paint(button, true)
        ui.add(card.body, button, 8)
    }
    card.root.alpha = if (done || next) 1f else 0.5f
}

/** First run, in three stages: the microphone, the keyboard, then a language and a live try. */
internal fun SettingsActivity.wizardPage(page: LinearLayout) {
    val steps = steps() // turn on, switch to, microphone, language
    val state = steps.map { it.done() }
    val stage = when {
        !state[2] -> 0
        !state[0] || !state[1] -> 1
        else -> 2
    }
    live.add { if (steps.map { it.done() } != state) redraw() }

    // asked first, with the phone's own language already chosen
    if (stage == 0) languageChoice(page)
    ui.add(page, Hero(this) {
        Tongue.tr(when {
            stage == 0 -> "Let Dictagram hear you"
            stage == 1 -> "Set up your keyboard"
            state[3] -> "Try it now"
            else -> "Pick your languages"
        })
    }, 2)
    // thin segments, not pills: nothing here looks pressable
    val bar = ui.line()
    for (i in 0..2) bar.addView(View(this).apply {
        background = if (i <= stage) ui.blue(3) else ui.shape(Palette.CHIP, 3)
    }, LinearLayout.LayoutParams(0, ui.dp(5), 1f).apply { setMargins(ui.dp(3), 0, ui.dp(3), 0) })
    ui.add(page, bar, 14)
    ui.title(page, Tongue.format("Step %d of %d \u00b7 %s", stage + 1, 3,
        Tongue.tr(listOf("Microphone", "Keyboard", "Try it")[stage])))

    when (stage) {
        0 -> {
            stepCard(page, 2, steps[2], false, true)
            ui.note(page, "Your voice and typing stay on this phone. The internet is for downloads and updates.")
            ui.link(page, "Nothing appeared? Open app settings") {
                startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$packageName")))
            }
        }
        1 -> {
            for (i in 0..1) stepCard(page, i, steps[i], state[i], i == state.indexOf(false))
            ui.note(page, "Android warns about every new keyboard. You can switch back at any time.")
        }
        else -> if (!state[3]) {
            ui.note(page, "Download at least one language below to continue.")
            languagesPage(page)
        } else {
            ui.note(page, "Type, or tap the mic on the keyboard and speak.")
            trying = true
            tryField(page)
            ui.actions(page, listOf("Finish setup" to { finishWizard() }))
        }
    }
    ui.link(page, "Skip setup", Palette.GREY) { finishWizard() }
}

private fun SettingsActivity.finishWizard() {
    prefs().edit().putBoolean("wizardDone", true).apply()
    wizard = false
    trying = false
    currentFocus?.let {
        (getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager).hideSoftInputFromWindow(it.windowToken, 0)
    }
    show("dictation")
}
