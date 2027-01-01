package me.yu7400ki.koton.compose

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ComponentName
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.content.pm.ResolveInfo
import android.graphics.Rect as AndroidRect
import android.view.ActionMode
import android.view.Menu
import android.view.MenuItem
import android.view.View
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.roundToIntRect
import kotlinx.coroutines.flow.first

/**
 * An action of the app in [ReaderDefaults.SelectionMenu].
 *
 * @param label the name in the menu.
 * @param onClick called when the user chooses the action, after the menu has closed.
 */
public class SelectionMenuItem(
    /** The name in the menu. */
    public val label: String,
    /** Called when the user chooses the action, after the menu has closed. */
    public val onClick: (SelectedText) -> Unit
)

/** The longest text that other apps can receive. The system limits the size of what one app sends to another. */
private const val LONGEST_SENT_TEXT = 100_000

/** The least height in dp beside a text in which the system places a menu, with the space around the menu. */
private const val MENU_HEIGHT_DP = 64

/** Shows the menu of the device for [selected] over the reader while it is in the composition. */
@Composable
internal fun FloatingSelectionMenu(selected: SelectedText, items: List<SelectionMenuItem>) {
    val view = LocalView.current
    val currentItems by rememberUpdatedState(items)
    var origin by remember { mutableStateOf<Offset?>(null) }
    Spacer(Modifier.fillMaxSize().onGloballyPositioned { origin = it.positionInRoot() })
    val menu = remember(view, selected) { FloatingMenu(view, selected, { currentItems }, { origin ?: Offset.Zero }) }
    LaunchedEffect(menu) {
        snapshotFlow { origin }.first { it != null }
        try {
            menu.show()
            snapshotFlow { menu.anchor }.collect { menu.move() }
        } finally {
            menu.hide()
        }
    }
    val labels = items.map { it.label }
    LaunchedEffect(menu, labels) { menu.update() }
}

/** The menu of the device in [view] for [selected] on a reader at [origin]. */
private class FloatingMenu(
    private val view: View,
    private val selected: SelectedText,
    private val items: () -> List<SelectionMenuItem>,
    private val origin: () -> Offset
) : ActionMode.Callback2() {
    private var mode: ActionMode? = null

    /**
     * The actions at the places of their items in the menu. The part of the menu that opens from its last button keeps
     * the items of before when others with the same names replace them.
     */
    private val actions = mutableListOf<() -> Unit>()

    /** The labels of the items of the app in the menu. */
    private var labels: List<String>? = null

    private var lastAnchor = Rect.Zero

    /** The part of [view] that the menu stays clear of. It remains while the menu fades out after the selection ends. */
    val anchor: Rect
        get() {
            val origin = origin()
            val area = selected.control.menuAnchor(selected) { view.hasRoomBeside(it.translate(origin)) }
            if (area != null) lastAnchor = area.translate(origin)
            return lastAnchor
        }

    fun show() {
        mode = view.startActionMode(this, ActionMode.TYPE_FLOATING)
    }

    /** Follows a change of the items of the app. */
    fun update() {
        if (items().map { it.label } != labels) mode?.invalidate()
    }

    fun move() {
        mode?.invalidateContentRect()
    }

    fun hide() {
        val shown = mode
        mode = null
        shown?.finish()
    }

    override fun onCreateActionMode(mode: ActionMode, menu: Menu): Boolean = true

    override fun onPrepareActionMode(mode: ActionMode, menu: Menu): Boolean {
        menu.clear()
        actions.clear()
        menu.add(android.R.id.copy, view.context.getString(android.R.string.copy), MenuItem.SHOW_AS_ACTION_ALWAYS) {
            selected.copy()
        }
        val items = items()
        labels = items.map { it.label }
        items.forEach { item -> menu.add(Menu.NONE, item.label) { item.onClick(selected) } }
        if (!selected.isWhole) {
            menu.add(android.R.id.selectAll, view.context.getString(android.R.string.selectAll)) {
                selected.selectAll()
            }
        }
        if (selected.text.length <= LONGEST_SENT_TEXT) {
            for (app in view.context.appsForText()) {
                val label = app.loadLabel(view.context.packageManager)
                menu.add(Menu.NONE, label, MenuItem.SHOW_AS_ACTION_NEVER) { app.open(view.context, selected.text) }
            }
        }
        return true
    }

    private fun Menu.add(
        id: Int,
        label: CharSequence,
        showAsAction: Int = MenuItem.SHOW_AS_ACTION_IF_ROOM,
        action: () -> Unit
    ) {
        add(Menu.NONE, id, actions.size, label).setShowAsAction(showAsAction)
        actions += action
    }

    override fun onActionItemClicked(mode: ActionMode, item: MenuItem): Boolean {
        val action = actions.getOrNull(item.order) ?: return false
        selected.control.closeMenu(selected)
        hide()
        action()
        return true
    }

    override fun onDestroyActionMode(mode: ActionMode) {
        // The system ends the menu when it shows another one.
        if (this.mode != null) selected.control.closeMenu(selected)
        this.mode = null
    }

    override fun onGetContentRect(mode: ActionMode, view: View, outRect: AndroidRect) {
        with(anchor.roundToIntRect()) { outRect.set(left, top, right, bottom) }
    }
}

/** Returns whether the window has room for a menu above or below [rect], which is in this view. */
private fun View.hasRoomBeside(rect: Rect): Boolean {
    val frame = AndroidRect().also(::getWindowVisibleDisplayFrame)
    val (_, top) = IntArray(2).also(::getLocationOnScreen)
    val room = MENU_HEIGHT_DP * resources.displayMetrics.density
    return top + rect.top - frame.top >= room || frame.bottom - (top + rect.bottom) >= room
}

private fun textIntent() = Intent(Intent.ACTION_PROCESS_TEXT).setType("text/plain")

/** Returns the activities that take selected text and that this app can open. */
private fun Context.appsForText(): List<ResolveInfo> =
    packageManager.queryIntentActivities(textIntent(), 0).filter { canOpen(it.activityInfo) }

private fun Context.canOpen(activity: ActivityInfo): Boolean {
    if (activity.packageName == packageName) return true
    val permission = activity.permission
    return activity.exported &&
        (permission == null || checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED)
}

/** Opens this activity with [text], which it cannot change. */
private fun ResolveInfo.open(context: Context, text: String) {
    val intent =
        textIntent()
            .setComponent(ComponentName(activityInfo.packageName, activityInfo.name))
            .putExtra(Intent.EXTRA_PROCESS_TEXT, text)
            .putExtra(Intent.EXTRA_PROCESS_TEXT_READONLY, true)
    if (!context.isOfActivity()) intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    try {
        context.startActivity(intent)
    } catch (_: ActivityNotFoundException) {
        // The app was removed while the menu was shown.
    }
}

private tailrec fun Context.isOfActivity(): Boolean = when (this) {
    is Activity -> true
    is ContextWrapper -> baseContext.isOfActivity()
    else -> false
}
