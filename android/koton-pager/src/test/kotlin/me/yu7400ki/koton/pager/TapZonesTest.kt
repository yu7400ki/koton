package me.yu7400ki.koton.pager

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class TapZonesTest {
    @Test
    fun splitsTheWholeWidthIntoLeftWiderCenterAndRightZones() {
        val zones = TapZones.Default.spans(320f)
        val (left, center, right) = zones.map { it.end - it.start }

        assertEquals(Zone.entries, zones.map { it.zone })
        assertEquals(listOf(0f, zones[0].end, zones[1].end, 320f), zones.map { it.start } + zones.last().end)
        assertEquals(100f, left)
        assertEquals(120f, center)
        assertEquals(100f, right)
    }

    @Test
    fun aPlaceOutsideOfTheWidthBelongsToTheZoneNextToIt() {
        assertEquals(Zone.Left, TapZones.Default.zoneAt(-20f, 320f))
        assertEquals(Zone.Left, TapZones.Default.zoneAt(99f, 320f))
        assertEquals(Zone.Center, TapZones.Default.zoneAt(100f, 320f))
        assertEquals(Zone.Center, TapZones.Default.zoneAt(219f, 320f))
        assertEquals(Zone.Right, TapZones.Default.zoneAt(220f, 320f))
        assertEquals(Zone.Right, TapZones.Default.zoneAt(340f, 320f))
    }

    @Test
    fun theFractionSetsTheWidthOfTheSides() {
        val noSides = TapZones(sideFraction = 0f)
        assertEquals(Zone.Center, noSides.zoneAt(-20f, 320f))
        assertEquals(Zone.Center, noSides.zoneAt(340f, 320f))

        val noCenter = TapZones(sideFraction = 0.5f)
        assertEquals(Zone.Left, noCenter.zoneAt(159f, 320f))
        assertEquals(Zone.Right, noCenter.zoneAt(160f, 320f))
    }

    @Test
    fun aFractionOutsideOfTheRangeIsRejected() {
        for (fraction in listOf(-0.1f, 0.51f, Float.NaN)) {
            assertThrows(IllegalArgumentException::class.java) { TapZones(sideFraction = fraction) }
        }
    }

    @Test
    fun tappingTheSideOfTheNextPageTurnsForward() {
        val zones = TapZones.Default
        assertEquals(true, zones.turnsForward(Zone.Left, PageDirection.RightToLeft))
        assertEquals(false, zones.turnsForward(Zone.Right, PageDirection.RightToLeft))
        assertEquals(false, zones.turnsForward(Zone.Left, PageDirection.LeftToRight))
        assertEquals(true, zones.turnsForward(Zone.Right, PageDirection.LeftToRight))
    }

    @Test
    fun aSideCanTurnTheSameWayInBothDirections() {
        val zones = TapZones(left = SideTap.Forward, right = SideTap.Backward)
        for (direction in PageDirection.entries) {
            assertEquals(true, zones.turnsForward(Zone.Left, direction))
            assertEquals(false, zones.turnsForward(Zone.Right, direction))
        }
    }

    @Test
    fun noneTurnsNoPagesAndHasNoMiddle() {
        for (zone in Zone.entries) assertNull(TapZones.None.turnsForward(zone, PageDirection.RightToLeft))
        assertEquals(setOf(Zone.Left, Zone.Right), (0..319).map { TapZones.None.zoneAt(it.toFloat(), 320f) }.toSet())
    }

    @Test
    fun zonesAndLabelsWithTheSameValuesAreEqual() {
        assertEquals(TapZones.Default, TapZones())
        assertEquals(TapZones.Default.hashCode(), TapZones(sideFraction = 5f / 16f).hashCode())
        assertNotEquals(TapZones.Default, TapZones(left = SideTap.Forward))
        assertNotEquals(TapZones.Default, TapZones(sideFraction = 0.25f))
        assertNotEquals(TapZones.None, TapZones(left = SideTap.None, right = SideTap.None))

        assertEquals(ReaderPagerLabels(center = "Menu"), ReaderPagerLabels(center = "Menu"))
        assertEquals(ReaderPagerLabels(center = "Menu").hashCode(), ReaderPagerLabels(center = "Menu").hashCode())
        assertFalse(ReaderPagerLabels.Default == ReaderPagerLabels(nextPage = "Next"))
        assertTrue(ReaderPagerLabels.Default == ReaderPagerLabels())
    }
}
