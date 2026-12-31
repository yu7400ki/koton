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
    fun namesEachDependencyOnce() {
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
        assertEquals(licenses.size, licenses.map { it.name }.toSet().size)
        assertEquals(licenses.map { it.name }.sortedWith(String.CASE_INSENSITIVE_ORDER), licenses.map { it.name })
    }

    @Test
    fun hasTheTextOfEachLicense() {
        for (license in licenses) {
            assertTrue(license.name, license.license.isNotBlank())
            assertTrue(license.name, assets.open(license.file).use { it.readBytes() }.decodeToString().isNotBlank())
        }
    }
}
