package me.yu7400ki.koton

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.fonts.FontVariationAxis
import android.os.Debug
import android.util.Log
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import me.yu7400ki.koton.test.R
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** Tests of what only a device has: packaged files, the runtime of Android, and its cleaner. */
@RunWith(AndroidJUnit4::class)
class DeviceTest {
    private val context = InstrumentationRegistry.getInstrumentation().context
    private val options = LayoutOptions(fontSize = 40f)
    private val frame = LayoutFrame.grid(WritingMode.VerticalRl, characters = 20, lines = 10)

    private val document =
        buildDocument {
            repeat(100) {
                paragraph {
                    text("山川Aa、山川".repeat(5))
                    ruby("山川", "あか")
                    emphasis("山川")
                }
            }
        }

    @Test
    fun loadsPackagedFonts() {
        val data = context.resources.openRawResource(R.font.variable).use { it.readBytes() }
        assertArrayEquals("The resource is a copy of the fixture.", testFontData("variable.ttf"), data)

        val axes = listOf(FontVariationAxis("wght", 700f))
        val asset = LoadedFont.load(FontSource.asset(context, "variable.ttf", variations = axes))
        val resource = LoadedFont.load(FontSource.resource(context, R.font.variable, 0, axes))

        for (font in listOf(asset, resource)) {
            assertEquals(axes, font.faces.single().androidFont.axes.orEmpty().toList())
            assertTrue(font.layOut(document, options, frame).lines.isNotEmpty())
        }
    }

    @Test
    fun theSystemHasFontsForJapanese() {
        val document = buildDocument { paragraph("永遠の「あいう」、アイウ。") }
        val ids =
            listOf("serif", "sans-serif").associateWith { family ->
                val source = FontSource.system(family)
                val font = LoadedFont.load(source)
                val layout = font.layOut(document, options, frame)
                val android = font.faces.single().androidFont
                val axes = android.axes.orEmpty().toList()
                Log.i(
                    TAG,
                    "$family is ${android.file?.name} ${android.ttcIndex} $axes with ${font.faces.single().substitutions}"
                )
                assertEquals(source, FontSource.system(family))
                assertTrue(layout.missingCharacters.isEmpty())
                android
            }

        // Devices can lack a serif font for Japanese, which koton does not replace.
        Log.i(TAG, "The two families differ: ${ids["serif"] != ids["sans-serif"]}")
        for (weight in listOf(1, 400, 700, 1000)) {
            val android = FontSource.system("sans-serif", weight).open()
            Log.i(
                TAG,
                "sans-serif $weight is ${android.file?.name} ${android.style} ${android.axes.orEmpty().toList()}"
            )
        }
    }

    @Test
    fun laterDrawingAllocatesNothing() {
        val fonts =
            FontSet(
                body = FontSource.of(testFont("no-emphasis-marks.ttf")),
                latin = FontSource.of(testFont("latin.ttf"))
            )
        val document =
            buildDocument {
                repeat(100) {
                    paragraph { decorated(underline = Underline.Solid) { text("山川Aa、山川".repeat(5)) } }
                    paragraph {
                        ruby("山川", "あか")
                        emphasis("山川")
                    }
                }
            }
        val layout = LoadedFont.load(fonts).layOut(document, options, frame)
        val painter = DocumentPainter(Color.BLACK)
        val bitmap = Bitmap.createBitmap(1200, 1200, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        val lines = layout.linesOf(1)
        val draw = { painter.draw(canvas, layout, lines, alpha = 0.9f, fadeBefore = 200f, fadeAlpha = 0.5f) }
        repeat(3) { draw() }

        val count = countAllocations { repeat(100) { draw() } }

        Log.i(TAG, "100 drawings allocated $count objects")
        assertTrue(lines.any { line -> layout.drawing.shapes.any { it.line == line && it.isUnderline } })
        assertEquals(2, layout.drawing.runs.map { it.face }.distinct().size)
        assertEquals(0, count)
        assertTrue(countAllocations { repeat(100) { layout.linesOf(it) } } > 0)
    }

    @Test
    fun theFirstFadingWithAFontAllocatesNothing() {
        val painter = DocumentPainter(Color.BLACK)
        val canvas = Canvas(Bitmap.createBitmap(1200, 1200, Bitmap.Config.ARGB_8888))
        val counts =
            List(4) {
                val layout = loadTestFont().layOut(document, options, frame)
                val lines = layout.linesOf(0)
                painter.draw(canvas, layout, lines)
                countAllocations { painter.draw(canvas, layout, lines, fadeBefore = 200f) }
            }

        // The first drawing of all loads classes.
        assertEquals(listOf(0, 0, 0), counts.drop(1))
    }

    /** Returns the number of objects that [block] allocates on this thread. */
    @Suppress("DEPRECATION")
    private inline fun countAllocations(block: () -> Unit): Int {
        Debug.startAllocCounting()
        val before = Debug.getThreadAllocCount()
        block()
        val count = Debug.getThreadAllocCount() - before
        Debug.stopAllocCounting()
        return count
    }

    @Test
    fun unreachableLayoutsAndFontsAreFreed() {
        repeat(10) { layOutOnce() }
        val start = nativeMemoryAfterCollection()
        val kept = List(20) { layOutOnce() }
        val withKept = nativeMemoryAfterCollection()
        val sizeOfOne = (withKept - start) / kept.size

        var most = 0L
        repeat(10) {
            repeat(50) { layOutOnce() }
            most = maxOf(most, nativeMemoryAfterCollection() - withKept)
        }

        Log.i(TAG, "One layout has $sizeOfOne bytes. 500 unreachable ones left at most $most bytes.")
        assertTrue("$sizeOfOne", sizeOfOne > 10_000)
        assertTrue("$most of $sizeOfOne", most < sizeOfOne * 50)
        assertEquals(20, kept.count { it.lines.isNotEmpty() })
    }

    /** Lays the document out with a new font. */
    private fun layOutOnce(): DocumentLayout = loadTestFont().layOut(document, options, frame)

    private fun nativeMemoryAfterCollection(): Long {
        repeat(5) {
            Runtime.getRuntime().gc()
            System.runFinalization()
            Thread.sleep(50)
        }
        return Debug.getNativeHeapAllocatedSize()
    }

    private companion object {
        const val TAG = "KotonTest"
    }
}
