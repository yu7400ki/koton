package me.yu7400ki.koton.pager

import androidx.compose.runtime.Immutable

/**
 * The parts of the width that take taps: one at each side, and the middle between them.
 *
 * ```
 * // Both sides turn to the next page.
 * TapZones(left = SideTap.Forward, right = SideTap.Forward)
 * ```
 *
 * Zones with the same values are equal.
 *
 * While a screen reader explores the screen by touch, every tap of a finger is one of the middle.
 *
 * @param sideFraction the width of each side in relation to the width without the insets, from 0 to 0.5. The default of
 * 5/16 makes the middle 1.2 times as wide as a side. With 0.5, there is no middle.
 * @param left what a tap on the left side does. The default is [SideTap.ByDirection].
 * @param right what a tap on the right side does. The default is [SideTap.ByDirection].
 * @throws IllegalArgumentException when [sideFraction] is not from 0 to 0.5.
 */
@Immutable
public class TapZones(
    /** The width of each side in relation to the width without the insets. */
    public val sideFraction: Float = 5f / 16f,
    /** What a tap on the left side does. */
    public val left: SideTap = SideTap.ByDirection,
    /** What a tap on the right side does. */
    public val right: SideTap = SideTap.ByDirection
) {
    init {
        require(sideFraction in 0f..0.5f) { "sideFraction must be from 0 to 0.5, but it is $sideFraction" }
    }

    override fun equals(other: Any?): Boolean =
        other is TapZones && sideFraction == other.sideFraction && left == other.left && right == other.right

    override fun hashCode(): Int = (sideFraction.hashCode() * 31 + left.hashCode()) * 31 + right.hashCode()

    override fun toString(): String = "TapZones(sideFraction=$sideFraction, left=$left, right=$right)"

    public companion object {
        /** Each side turns to the page that lies on it, and takes 5/16 of the width. */
        public val Default: TapZones = TapZones()

        /** Leaves every tap to the page, also in the middle. Swipes and keys still turn pages. */
        public val None: TapZones = TapZones(sideFraction = 0.5f, left = SideTap.None, right = SideTap.None)
    }
}

/** What a tap on one side of a [ReaderPager] does. */
public enum class SideTap {
    /** Turns to the page that lies on the side. */
    ByDirection,

    /** Turns to the next page. */
    Forward,

    /** Turns to the page before. */
    Backward,

    /** Leaves the taps to the page. */
    None
}

internal enum class Zone { Left, Center, Right }

/** The part of the width from [start] to [end] that belongs to [zone]. */
internal data class ZoneSpan(val zone: Zone, val start: Float, val end: Float)

/** Returns the zones of [width] from the left to the right. A zone can be empty. */
internal fun TapZones.spans(width: Float): List<ZoneSpan> {
    val usable = width.coerceAtLeast(0f)
    val leftEnd = usable * sideFraction
    val centerEnd = usable - leftEnd
    return listOf(
        ZoneSpan(Zone.Left, start = 0f, end = leftEnd),
        ZoneSpan(Zone.Center, start = leftEnd, end = centerEnd),
        ZoneSpan(Zone.Right, start = centerEnd, end = usable)
    )
}

/** Returns the zone at [x] in [width]. A place outside of the width belongs to the zone next to it. */
internal fun TapZones.zoneAt(x: Float, width: Float): Zone {
    val spans = spans(width).filter { it.end > it.start }
    return (spans.firstOrNull { x < it.end } ?: spans.lastOrNull())?.zone ?: Zone.Center
}

/** Returns whether a tap on [zone] turns to the next page, or null when it does not turn pages. */
internal fun TapZones.turnsForward(zone: Zone, direction: PageDirection): Boolean? {
    val tap =
        when (zone) {
            Zone.Left -> left
            Zone.Center -> return null
            Zone.Right -> right
        }
    return when (tap) {
        SideTap.ByDirection -> (zone == Zone.Left) == (direction == PageDirection.RightToLeft)
        SideTap.Forward -> true
        SideTap.Backward -> false
        SideTap.None -> null
    }
}
