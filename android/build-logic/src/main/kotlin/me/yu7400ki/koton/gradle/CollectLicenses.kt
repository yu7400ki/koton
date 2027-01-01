package me.yu7400ki.koton.gradle

import org.gradle.api.file.DirectoryProperty
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.TaskAction

/** Collects the licenses of the crates that the native library consists of. */
abstract class CollectLicenses : CrateTask() {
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
}
