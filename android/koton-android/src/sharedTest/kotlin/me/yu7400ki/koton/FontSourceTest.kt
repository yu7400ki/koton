package me.yu7400ki.koton

import android.graphics.fonts.Font
import android.graphics.fonts.FontVariationAxis
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

@RunWith(AndroidJUnit4::class)
class FontSourceTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext

    @Test
    fun sourcesOfTheSameFileAreEqual() {
        val factories =
            listOf<(String, Int, List<FontVariationAxis>) -> FontSource>(
                { name, index, axes -> FontSource.asset(context, name, index, axes) },
                { name, index, axes -> FontSource.resource(context, name.length, index, axes) },
                { name, index, axes -> FontSource.file(File(name), index, axes) },
            )
        val all =
            factories.map { source ->
                val first = source("a", 0, axes(400f))
                val same = source("a", 0, axes(400f))
                assertEquals(first, same)
                assertEquals(first.hashCode(), same.hashCode())
                assertNotEquals(first, source("bc", 0, axes(400f)))
                assertNotEquals(first, source("a", 1, axes(400f)))
                assertNotEquals(first, source("a", 0, axes(500f)))
                assertNotEquals(first, source("a", 0, emptyList()))
                first
            }
        assertEquals(all.size, all.toSet().size)
    }

    @Test
    fun theContextMakesNoDifference() {
        val other = context.createConfigurationContext(context.resources.configuration)

        assertEquals(FontSource.asset(context, "a"), FontSource.asset(other, "a"))
        assertEquals(FontSource.resource(context, 1), FontSource.resource(other, 1))
    }

    @Test
    fun laterChangesOfTheListMakeNoDifference() {
        val axes = axes(400f).toMutableList()
        val source = FontSource.file(File("a"), variations = axes)

        axes.clear()

        assertEquals(FontSource.file(File("a"), variations = axes(400f)), source)
    }

    @Test
    fun sourcesOfEqualFontsAreEqual() {
        val font = testFont()

        assertSame(font, FontSource.of(font).open())
        assertEquals(FontSource.of(font), FontSource.of(font))
        assertEquals(FontSource.of(font), FontSource.of(Font.Builder(font).build()))
        assertNotEquals(FontSource.of(font), FontSource.of(testFont("cff.otf")))
    }

    @Test
    fun opensAFileWithItsIndexAndVariations() {
        val collection = FontSource.file(testFontFile("collection.ttc"), index = 1).open()
        val variable = FontSource.file(testFontFile("variable.ttf"), variations = axes(700f)).open()

        assertEquals(1, collection.ttcIndex)
        assertEquals(axes(700f), variable.axes.orEmpty().toList())
    }

    @Test
    fun setsWithEqualValuesAreEqual() {
        val (a, b, c) = listOf("a", "b", "c").map { FontSource.file(File(it)) }
        val sets = {
            listOf(
                FontSet(a),
                FontSet(b),
                FontSet(a, latin = b),
                FontSet(a, latin = b, latinScale = 0.9f),
                FontSet(a, fallbacks = listOf(b)),
                FontSet(a, fallbacks = listOf(b, c)),
                FontSet(a, fallbacks = listOf(c, b)),
                FontSet(a, named = mapOf("b" to b)),
                FontSet(a, named = mapOf("c" to b)),
                FontSet(a, named = mapOf("b" to FontSet(b, latin = c))),
            )
        }

        assertEquals(sets(), sets())
        assertEquals(sets().map { it.hashCode() }, sets().map { it.hashCode() })
        assertEquals(sets().size, sets().toSet().size)
        assertNotEquals(FontSet(a), a)
    }

    @Test
    fun laterChangesOfTheValuesOfASetMakeNoDifference() {
        val (a, b) = listOf("a", "b").map { FontSource.file(File(it)) }
        val fallbacks = mutableListOf(b)
        val named = mutableMapOf<String, FontSpec>("b" to b)
        val set = FontSet(a, fallbacks = fallbacks, named = named)

        fallbacks.clear()
        named.clear()

        assertEquals(FontSet(a, fallbacks = listOf(b), named = mapOf("b" to b)), set)
    }

    @Test
    fun sourcesOfTheSystemHaveAFamilyAndAWeight() {
        assertEquals(FontSource.system("serif"), FontSource.system("serif", 400))
        assertNotEquals(FontSource.system("serif"), FontSource.system("serif", 700))
        assertNotEquals(FontSource.system("serif"), FontSource.system("sans-serif"))
        for (weight in listOf(0, 1001)) {
            assertThrows(IllegalArgumentException::class.java) { FontSource.system("serif", weight) }
        }
    }

    private fun axes(weight: Float) = listOf(FontVariationAxis("wght", weight))
}
