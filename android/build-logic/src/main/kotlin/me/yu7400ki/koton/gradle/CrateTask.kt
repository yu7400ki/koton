package me.yu7400ki.koton.gradle

import groovy.json.JsonSlurper
import java.io.ByteArrayOutputStream
import java.io.File
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity

/** A task about the crates that the native library consists of. */
abstract class CrateTask : CargoTask() {
    /** Has the versions of the crates. */
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val lockFile: RegularFileProperty

    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val manifest: RegularFileProperty

    protected class Crate(val name: String, val version: String, val license: String, val directory: File) {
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
            val text = CrateTask::class.java.getResource("/licenses/$license.txt")
            return checkNotNull(text) { "$name has no license file, and there is no text of $license." }.readText()
        }
    }

    protected fun cratesOfLibrary(): List<Crate> {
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
