package me.yu7400ki.koton.aozora.ui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

@RunWith(RobolectricTestRunner::class)
class LicensesTest {
    private val assets = RuntimeEnvironment.getApplication().assets
    private val licenses = readLicenses(assets)

    @Test
    fun hasEachDependencyInOneLicense() {
        val libraries = System.getProperty("aozora.libraries")!!.split(',')
        val published = javaClass.getResource("/META-INF/koton-android/THIRD-PARTY-LICENSES.txt")!!
        val crates = Regex(
            "^(\\S+ \\S+): ",
            RegexOption.MULTILINE
        ).findAll(published.readText().substringBefore("----"))
        val expected = libraries + crates.map { it.groupValues[1] }
        val others =
            listOf(
                "aozora2html のアクセント文字の表",
                "Google Material Icons",
                "JIS X 0213 の表",
                "koton",
                "Noto Serif JP",
                "Rust Standard Library"
            )
        assertEquals((expected + others).sorted(), licenses.flatMap { it.parts }.sorted())
        assertEquals(licenses.size, licenses.map { it.id }.toSet().size)
        assertEquals(licenses.map { it.id }.sortedWith(String.CASE_INSENSITIVE_ORDER), licenses.map { it.id })
    }

    @Test
    fun namesTheLibrariesOfAndroidXByTheirGroups() {
        val names = licenses.associate { it.name to it.parts.map { part -> part.substringBeforeLast(':') } }
        val foundation = listOf("foundation-android", "foundation-layout-android")
        assertEquals(foundation.map { "androidx.compose.foundation:$it" }, names["AndroidX Compose Foundation"])
        assertTrue("AndroidX Compose UI" in names)
        for ((name, parts) in names) {
            val groups = parts.filter { it.startsWith("androidx.") }.map { it.substringBefore(':') }
            assertEquals(name, if (name.startsWith("AndroidX ")) 1 else 0, groups.toSet().size)
        }
    }

    @Test
    fun hasTheTextOfEachLicense() {
        for (license in licenses) {
            assertTrue(license.name, license.license.isNotBlank())
            val text = textOf(license)
            assertTrue(license.name, text.isNotBlank())
            assertEquals(license.name, text.withoutSpaces(), licenseParagraphs(text).joinToString("").withoutSpaces())
        }
    }

    @Test
    fun joinsOnlyTheLinesOfASentence() {
        val apache = paragraphsOf("AndroidX Core")
        assertEquals("Apache License\nVersion 2.0, January 2004\nhttp://www.apache.org/licenses/", apache[0])
        assertTrue(apache.drop(1).none { '\n' in it })
        val font = paragraphsOf("Noto Serif JP")
        assertTrue(font[2], font[2].matches(Regex("-+\nSIL OPEN FONT LICENSE Version 1.1 - 26 February 2007\n-+")))
        assertEquals(listOf("PREAMBLE", "The goals"), font[3].lines().map { it.take(9).trim() })
        val copyrights = paragraphsOf("JIS X 0213 の表")[1]
        assertEquals(3, copyrights.lines().count { it.startsWith("Copyright (C)") })
        val mozilla = paragraphsOf("uniffi")
        assertEquals("1. Definitions\n--------------", mozilla[1])
        assertEquals("1.8. \"License\"\nmeans this document.", mozilla.single { it.startsWith("1.8.") })
        assertEquals(2, mozilla.count(::isBox))
    }

    private fun textOf(license: License) = assets.open(license.file).use { it.readBytes() }.decodeToString()

    private fun paragraphsOf(name: String) = licenseParagraphs(textOf(licenses.single { it.name == name }))

    private fun String.withoutSpaces() = filterNot { it.isWhitespace() }
}
