package me.yu7400ki.koton.test

import android.accessibilityservice.AccessibilityServiceInfo
import android.content.Context
import android.graphics.Rect
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeProvider
import android.view.accessibility.AccessibilityRecord
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.onRoot
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf

/** The extra of a node in which Compose tells tests the id of the node that is read after it. */
private const val TRAVERSAL_BEFORE = "android.view.accessibility.extra.EXTRA_DATA_TEST_TRAVERSALBEFORE_VAL"

/** Finds and reads the parts of the screen of [composeRule] as a screen reader does. */
class ScreenReader(private val composeRule: ComposeContentTestRule) {
    fun turnOn() {
        val manager = RuntimeEnvironment.getApplication().getSystemService(Context.ACCESSIBILITY_SERVICE)
        with(shadowOf(manager as AccessibilityManager)) {
            setEnabledAccessibilityServiceList(listOf(AccessibilityServiceInfo()))
            setEnabled(true)
            setTouchExplorationEnabled(true)
        }
    }

    private val view: View
        get() = (composeRule.onRoot().fetchSemanticsNode().root as ViewRootForTest).view

    /**
     * What a screen reader finds: the [parts] with a name, in which a part is after the one that it is inside of, and
     * the [order] in which it reads those that are not only a surrounding.
     */
    class Reading(val parts: List<String>, val order: List<String>)

    /** Reads the nodes that the system gives to a screen reader, which leaves out the covered ones. */
    fun read(): Reading {
        val parts = mutableListOf<String>()
        val next = mutableMapOf<Int, Int>()
        visitNodes { id, info ->
            (info.contentDescription ?: info.text)?.let { parts += "$it" }
            info.extras.getInt(TRAVERSAL_BEFORE, -1).let { if (it != -1) next[id] = it }
        }
        val order = generateSequence(next.keys.firstOrNull { it !in next.values }) { next[it] }.mapNotNull(::nameOf)
        return Reading(parts, order.toList())
    }

    /** Calls [onNode] for each node, and for one that surrounds others before them. */
    private fun visitNodes(onNode: (id: Int, info: AccessibilityNodeInfo) -> Unit) {
        val view = view
        val getChildId = AccessibilityNodeInfo::class.java.getMethod("getChildId", Int::class.java)

        fun visit(id: Int) {
            val info = view.accessibilityNodeProvider.createAccessibilityNodeInfo(id) ?: return
            onNode(id, info)
            for (index in 0 until info.childCount) visit((getChildId.invoke(info, index) as Long shr 32).toInt())
        }
        composeRule.runOnUiThread { visit(AccessibilityNodeProvider.HOST_VIEW_ID) }
    }

    /** Goes to the part [name], after which the window draws. */
    fun focus(name: String) {
        var found: Int? = null
        visitNodes { id, info -> if ("${info.contentDescription ?: info.text}" == name) found = id }
        val id = checkNotNull(found) { "A screen reader does not find $name" }
        composeRule.runOnUiThread {
            view.accessibilityNodeProvider.performAction(id, AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS, null)
            view.viewTreeObserver.dispatchOnDraw()
        }
    }

    /** Returns the area on the screen of the part on which the screen reader is. */
    fun boundsOfFocus(): Rect = composeRule.runOnUiThread {
        val focus = AccessibilityNodeInfo.FOCUS_ACCESSIBILITY
        Rect().also(checkNotNull(view.accessibilityNodeProvider.findFocus(focus))::getBoundsInScreen)
    }

    /** Returns the text of the part that a screen reader selects for a touch at [point]. */
    fun touchExplored(point: Offset): String? {
        val selected = mutableListOf<Int>()
        val view = view
        val parent = view.parent as ViewGroup
        parent.accessibilityDelegate =
            object : View.AccessibilityDelegate() {
                override fun onRequestSendAccessibilityEvent(
                    host: ViewGroup,
                    child: View,
                    event: AccessibilityEvent
                ): Boolean {
                    if (event.eventType == AccessibilityEvent.TYPE_VIEW_HOVER_ENTER) {
                        val source = AccessibilityRecord::class.java.getMethod("getSourceNodeId").invoke(event) as Long
                        selected += (source shr 32).toInt()
                    }
                    return true
                }
            }
        composeRule.runOnIdle {
            val now = SystemClock.uptimeMillis()
            for (action in listOf(MotionEvent.ACTION_HOVER_ENTER, MotionEvent.ACTION_HOVER_MOVE)) {
                val event = MotionEvent.obtain(now, now, action, point.x, point.y, 0)
                event.source = InputDevice.SOURCE_TOUCHSCREEN
                view.dispatchGenericMotionEvent(event)
                event.recycle()
            }
        }
        return selected.lastOrNull()?.let(::nameOf)
    }

    private fun nameOf(id: Int): String? {
        val hasId = SemanticsMatcher("has the id $id") { it.id == id }
        return nameOf(composeRule.onNode(hasId, useUnmergedTree = true).fetchSemanticsNode())
    }

    /** Returns the description or the text of [node], or that of a part inside, or null without one. */
    private fun nameOf(node: SemanticsNode): String? =
        node.config.getOrNull(SemanticsProperties.ContentDescription)?.single()
            ?: node.config.getOrNull(SemanticsProperties.Text)?.joinToString("")
            ?: node.children.firstNotNullOfOrNull(::nameOf)
}
