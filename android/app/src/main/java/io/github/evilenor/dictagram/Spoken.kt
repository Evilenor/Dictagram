package io.github.evilenor.dictagram

import android.content.Context
import android.graphics.Rect
import android.os.Build
import android.os.Bundle
import android.view.MotionEvent
import android.view.View
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction
import android.view.accessibility.AccessibilityNodeProvider

/** One thing a screen reader can find on a drawn view. [id] stays the same while the thing stays in its place. */
internal class Part(
    val id: Int,
    val box: Rect,
    val name: String,
    /** a key that writes: the screen reader may press it as the finger lifts */
    val typing: Boolean = false,
    /** null for text that is only read */
    val click: (() -> Unit)? = null,
    val hold: (() -> Unit)? = null,
    /** what the screen reader's actions menu offers */
    val more: List<Pair<String, () -> Unit>> = emptyList(),
)

/** Stands in for the child views a canvas does not have, so TalkBack can find, read and press what is drawn. */
@Suppress("DEPRECATION")
internal class Spoken(private val view: View, private val parts: () -> List<Part>) : AccessibilityNodeProvider() {
    private val manager = view.context.getSystemService(Context.ACCESSIBILITY_SERVICE) as AccessibilityManager
    private var over = NONE
    private var focus = NONE

    /** a finger on the screen explores instead of pressing */
    val on get() = manager.isTouchExplorationEnabled

    private fun part(id: Int) = parts().firstOrNull { it.id == id }

    override fun createAccessibilityNodeInfo(id: Int): AccessibilityNodeInfo? {
        if (id == HOST_VIEW_ID) {
            val node = AccessibilityNodeInfo.obtain(view)
            view.onInitializeAccessibilityNodeInfo(node)
            for (part in parts()) node.addChild(view, part.id)
            return node
        }
        val part = part(id) ?: return null
        val node = AccessibilityNodeInfo.obtain(view, id)
        node.packageName = view.context.packageName
        node.className = kind(part)
        node.contentDescription = part.name
        node.setParent(view)
        val at = IntArray(2)
        view.getLocationOnScreen(at)
        node.setBoundsInParent(part.box)
        node.setBoundsInScreen(Rect(part.box).apply { offset(at[0], at[1]) })
        node.isEnabled = true
        node.isVisibleToUser = view.isShown
        node.isFocusable = true
        node.isAccessibilityFocused = focus == id
        node.addAction(
            if (focus == id) AccessibilityAction.ACTION_CLEAR_ACCESSIBILITY_FOCUS
            else AccessibilityAction.ACTION_ACCESSIBILITY_FOCUS)
        if (part.click != null) {
            node.isClickable = true
            node.addAction(AccessibilityAction.ACTION_CLICK)
        }
        if (part.hold != null) {
            node.isLongClickable = true
            node.addAction(AccessibilityAction.ACTION_LONG_CLICK)
        }
        part.more.forEachIndexed { i, action -> node.addAction(AccessibilityAction(OWN + i, action.first)) }
        if (Build.VERSION.SDK_INT >= 29) node.isTextEntryKey = part.typing
        return node
    }

    override fun performAction(id: Int, action: Int, arguments: Bundle?): Boolean {
        if (id == HOST_VIEW_ID) return view.performAccessibilityAction(action, arguments)
        val part = part(id) ?: return false
        when (action) {
            AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS -> {
                if (focus == id) return false
                focus = id
                view.invalidate()
                tell(part, AccessibilityEvent.TYPE_VIEW_ACCESSIBILITY_FOCUSED)
            }
            AccessibilityNodeInfo.ACTION_CLEAR_ACCESSIBILITY_FOCUS -> {
                if (focus != id) return false
                focus = NONE
                view.invalidate()
                tell(part, AccessibilityEvent.TYPE_VIEW_ACCESSIBILITY_FOCUS_CLEARED)
            }
            AccessibilityNodeInfo.ACTION_CLICK -> {
                val click = part.click ?: return false
                click()
                tell(part, AccessibilityEvent.TYPE_VIEW_CLICKED)
            }
            AccessibilityNodeInfo.ACTION_LONG_CLICK -> (part.hold ?: return false)()
            else -> (part.more.getOrNull(action - OWN) ?: return false).second()
        }
        return true
    }

    /** Follows the exploring finger; true when something of this view is under it. */
    fun hover(e: MotionEvent): Boolean {
        val now = if (e.actionMasked == MotionEvent.ACTION_HOVER_EXIT) null
        // the last one lies on top, as it was listed
        else parts().lastOrNull { it.box.contains(e.x.toInt(), e.y.toInt()) }
        val to = now?.id ?: NONE
        if (to != over) {
            val was = over
            over = to
            if (now != null) tell(now, AccessibilityEvent.TYPE_VIEW_HOVER_ENTER)
            if (was != NONE) part(was)?.let { tell(it, AccessibilityEvent.TYPE_VIEW_HOVER_EXIT) }
        }
        return now != null
    }

    /** What is drawn changed: the screen reader asks for it again. */
    fun changed() {
        if (manager.isEnabled) view.sendAccessibilityEvent(AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED)
    }

    private fun kind(part: Part) = if (part.click == null) "android.widget.TextView" else "android.widget.Button"

    private fun tell(part: Part, type: Int) {
        if (!manager.isEnabled) return
        val event = AccessibilityEvent.obtain(type)
        event.packageName = view.context.packageName
        event.className = kind(part)
        event.contentDescription = part.name
        event.setSource(view, part.id)
        view.parent?.requestSendAccessibilityEvent(view, event)
    }

    private companion object {
        const val NONE = -2
        /** ids of the app's own actions: above the range Android keeps for its own */
        const val OWN = 0x02000000
    }
}
