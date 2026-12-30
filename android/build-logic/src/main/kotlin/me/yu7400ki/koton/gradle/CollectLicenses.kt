package me.yu7400ki.koton.gradle

import groovy.json.JsonSlurper
import java.io.ByteArrayOutputStream
import java.io.File
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction

/** Collects the licenses of the crates that the native library consists of. */
abstract class CollectLicenses : CargoTask() {
    /** Has the versions of the crates. */
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val lockFile: RegularFileProperty

    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val manifest: RegularFileProperty

    /** Has the licenses at the path that they have in the library. */
    @get:OutputDirectory
    abstract val outputDirectory: DirectoryProperty

    @TaskAction
    fun collect() {
        val crates = cratesOfLibrary()
        val texts = crates.associateWith { it.licenseTexts() }
        val cratesOfText =
            texts.entries
                .flatMap { (crate, texts) -> texts.map { it to crate } }
                .groupBy({ it.first }, { it.second })
        val document =
            buildString {
                appendLine("The library libkoton_ffi.so contains the Rust standard library, which is available under")
                appendLine("MIT OR Apache-2.0 at https://github.com/rust-lang/rust, and these crates.")
                appendLine()
                for (crate in crates) {
                    appendLine("${crate.name} ${crate.version}: ${crate.license}")
                    appendLine("  https://crates.io/crates/${crate.name}/${crate.version}")
                }
                for ((text, crates) in cratesOfText) {
                    appendLine()
                    appendLine("-".repeat(80))
                    appendLine(crates.joinToString { it.name })
                    appendLine()
                    appendLine(text)
                }
            }
        val file = outputDirectory.file("META-INF/koton-android/THIRD-PARTY-LICENSES.txt").get().asFile
        file.parentFile.mkdirs()
        file.writeText(document)
    }

    private class Crate(val name: String, val version: String, val license: String, val directory: File) {
        /**
         * Returns the texts of the license files, or that of the MIT License alone when the crate offers it among
         * others. A crate without files gets the text of the license that its manifest names.
         */
        fun licenseTexts(): List<String> {
            val all = directory.listFiles().orEmpty().filter { it.isFile && LICENSE_FILE.containsMatchIn(it.name) }
            val mit = all.filter { "MIT" in it.name }
            val files = if (mit.isEmpty() || " AND " in license) all else mit
            val texts = files.sortedBy { it.name }.map { it.readText() }.ifEmpty { listOf(textOfLicense()) }
            return texts.map { it.replace("\r\n", "\n").trim('\n') }
        }

        private fun textOfLicense(): String {
            val text = CollectLicenses::class.java.getResource("/licenses/$license.txt")
            return checkNotNull(text) { "$name has no license file, and there is no text of $license." }.readText()
        }
    }

    private fun cratesOfLibrary(): List<Crate> {
        val tree =
            read(
                *arrayOf("tree", "--package=koton-ffi", "--locked", "--prefix=none", "--format={p}"),
                *arrayOf("--edges=normal,no-proc-macro", "--target=aarch64-linux-android")
            )
        val names = tree.lines().filter { it.isNotBlank() }.map { it.split(' ').take(2) }.toSet()
        val metadata = JsonSlurper().parseText(read("metadata", "--format-version=1", "--locked")) as Map<*, *>
        val packages = (metadata["packages"] as List<*>).map { it as Map<*, *> }
        return packages
            .filter { listOf(it["name"], "v${it["version"]}") in names && it["source"] != null }
            .map {
                Crate(
                    name = it["name"] as String,
                    version = it["version"] as String,
                    license = it["license"] as String,
                    directory = File(it["manifest_path"] as String).parentFile
                )
            }.sortedBy { it.name }
    }

    private fun read(vararg arguments: String): String {
        val output = ByteArrayOutputStream()
        execOperations.exec {
            workingDir(workspace)
            commandLine("cargo", *arguments)
            standardOutput = output
        }
        return output.toString(Charsets.UTF_8)
    }

    private companion object {
        val LICENSE_FILE = Regex("^(licen[sc]e|copying|copyright|notice|unlicense)", RegexOption.IGNORE_CASE)
    }
}
