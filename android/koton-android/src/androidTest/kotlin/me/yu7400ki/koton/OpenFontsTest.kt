package me.yu7400ki.koton

import android.content.Context
import android.content.ContextWrapper
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.util.Locale
import me.yu7400ki.koton.test.R
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** Tests of what an equal source gives after its font has changed. The files of a computer cannot change while in use. */
@RunWith(AndroidJUnit4::class)
class OpenFontsTest {
    private val context = InstrumentationRegistry.getInstrumentation().context
    private val options = LayoutOptions(fontSize = 20f)
    private val frame = LayoutFrame.grid(WritingMode.VerticalRl, characters = 20, lines = 10)
    private val document = buildDocument { paragraph("山川「あいう」、AA。") }

    // Longer than a page of the memory, which the new one leaves without a file.
    private val old = checkNotNull(javaClass.getResourceAsStream("/KotonTestSerif-Regular.otf")).use { it.readBytes() }
    private val new = testFontData("latin.ttf")

    @Test
    fun aRenamedFileIsOpenedAgain() = assertOpensAgain { file ->
        assertTrue(temporaryFile(new).renameTo(file))
    }

    @Test
    fun aFileWithOtherContentIsOpenedAgain() = assertOpensAgain { file ->
        file.writeBytes(new)
    }

    /** Asserts that a source of a file gives the new font after [update] of the file, with and without uses of the old one. */
    private fun assertOpensAgain(update: (File) -> Unit) {
        for (isKept in listOf(true, false)) {
            val file = temporaryFile(old)

            fun loadOld() = LoadedFont.load(FontSource.file(file)).also { assertHas(it, old) }
            val kept = if (isKept) loadOld() else null
            if (!isKept) loadOld()
            update(file)

            val font = LoadedFont.load(FontSource.file(file))
            assertHas(font, new)
            assertSame(font.faces.single(), LoadedFont.load(FontSource.file(file)).faces.single())
            assertEquals(isKept, kept?.faces?.isNotEmpty() ?: false)
        }
    }

    @Test
    fun aFileWithTheSameSizeAndTimeIsOpenedAgain() {
        val file = temporaryFile(old)
        val time = file.lastModified()
        val font = LoadedFont.load(FontSource.file(file))
        // The clock of a file system has steps of some milliseconds.
        Thread.sleep(50)
        file.writeBytes(old)
        assertTrue(file.setLastModified(time))

        assertNotSame(font.faces.single(), LoadedFont.load(FontSource.file(file)).faces.single())
    }

    @Test
    fun aResourceIsThatOfTheConfiguration() {
        val resources = context.applicationContext.resources
        val initial = Configuration(resources.configuration)

        @Suppress("DEPRECATION")
        fun loadIn(locale: Locale): LoadedFont {
            resources.updateConfiguration(Configuration(initial).apply { setLocale(locale) }, resources.displayMetrics)
            return LoadedFont.load(FontSource.resource(context, R.font.localized))
        }
        try {
            val fonts = listOf(Locale.ENGLISH, Locale.JAPANESE, Locale.ENGLISH).map(::loadIn)

            assertHas(fonts[0], testFontData("variable.ttf"))
            assertHas(fonts[1], testFontData("symbols.ttf"))
            assertSame(fonts[0].faces.single(), fonts[2].faces.single())
        } finally {
            @Suppress("DEPRECATION")
            resources.updateConfiguration(initial, resources.displayMetrics)
        }
    }

    @Test
    fun packagesShareNoFiles() {
        val other =
            object : ContextWrapper(context) {
                override fun getApplicationContext(): Context = this

                override fun getPackageName(): String = "other"
            }
        for (source in listOf<(Context) -> FontSource>(
            { FontSource.asset(it, "variable.ttf") },
            { FontSource.resource(it, R.font.variable) }
        )) {
            val fonts = listOf(context, other, context).map { LoadedFont.load(source(it)).faces.single() }
            assertNotSame(fonts[0], fonts[1])
            assertSame(fonts[0], fonts[2])
        }
    }

    @Test
    fun aContextForAnotherPackageHasTheFilesOfThatPackage() {
        val other = context.createPackageContext("com.android.shell", 0)
        assertNull(other.applicationContext)

        for (source in listOf(FontSource.asset(other, "variable.ttf"), FontSource.resource(other, 0x7F_FF_FF_FF))) {
            val exception = assertThrows(KotonException::class.java) { LoadedFont.load(source) }
            assertEquals(KotonException.Reason.FontNotFound, exception.reason)
        }
    }

    /** Asserts that [font] has [data], and that text can be laid out and drawn with it. */
    private fun assertHas(font: LoadedFont, data: ByteArray) {
        val buffer = font.faces.single().androidFont.buffer.duplicate().apply { clear() }
        assertArrayEquals(data, ByteArray(buffer.capacity()).also(buffer::get))
        val layout = font.layOut(document, options, frame)
        val bitmap = Bitmap.createBitmap(200, 200, Bitmap.Config.ARGB_8888)
        DocumentPainter(Color.BLACK).draw(Canvas(bitmap), layout, layout.linesOf(0))
        assertEquals(document.end, layout.lines.last().range.end)
    }
}
