package me.yu7400ki.koton.gradle

import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Properties
import java.util.zip.ZipFile
import javax.inject.Inject
import org.gradle.api.DefaultTask
import org.gradle.api.GradleException
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputDirectory
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.Internal
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.process.ExecOperations

/** The size of the largest memory pages of the devices. */
private const val PAGE_SIZE = 16 * 1024

private val abis = setOf("arm64-v8a", "armeabi-v7a", "x86", "x86_64")

/** Checks what an AAR has to have for the apps that use it, and the native libraries of its dependencies. */
abstract class CheckAar : DefaultTask() {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val aar: RegularFileProperty

    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NAME_ONLY)
    abstract val dependencies: ConfigurableFileCollection

    @get:Input
    abstract val minCompileSdk: Property<String>

    @TaskAction
    fun check() {
        val problems = mutableListOf<String>()
        ZipFile(aar.get().asFile).use { aar ->
            if (aar.getEntry("proguard.txt") == null) {
                problems += "The AAR has no rules for R8."
            }
            val metadata = aar.getEntry("META-INF/com/android/build/gradle/aar-metadata.properties")
            val properties = Properties().apply { aar.getInputStream(metadata).use(::load) }
            val actual = properties["minCompileSdk"]
            if (actual != minCompileSdk.get()) {
                problems += "The minCompileSdk of the AAR is $actual instead of ${minCompileSdk.get()}."
            }
        }
        for (file in listOf(aar.get().asFile) + dependenciesWithLibraries()) {
            problems += problemsOfLibraries(file)
        }
        if (problems.isNotEmpty()) {
            throw GradleException(problems.joinToString("\n"))
        }
    }

    private fun dependenciesWithLibraries(): List<File> {
        val files = dependencies.files.filter { file -> ZipFile(file).use { it.nativeLibraries().isNotEmpty() } }
        return files.ifEmpty { throw GradleException("No dependency has the native libraries of the bindings.") }
    }

    private fun problemsOfLibraries(file: File): List<String> = ZipFile(file).use { zip ->
        val libraries = zip.nativeLibraries()
        logger.info("{} has {}", file.name, libraries.keys)
        val missing = abis - libraries.keys.map { it.split('/')[1] }.toSet()
        val misaligned = libraries.filterValues { !isAligned(it) }.keys
        missing.map { "${file.name} has no library for $it." } +
            misaligned.map { "A segment of $it in ${file.name} is not aligned to 16 KB." }
    }

    private fun ZipFile.nativeLibraries(): Map<String, ByteBuffer> = entries()
        .asSequence()
        .filter { it.name.startsWith("jni/") && it.name.endsWith(".so") }
        .associate { it.name to ByteBuffer.wrap(getInputStream(it).use { stream -> stream.readBytes() }) }

    /** Returns whether each segment to load of the ELF file [library] is aligned to the largest pages. */
    private fun isAligned(library: ByteBuffer): Boolean {
        library.order(ByteOrder.LITTLE_ENDIAN)
        val is64Bit = library.get(4).toInt() == 2
        val offset = if (is64Bit) library.getLong(32).toInt() else library.getInt(28)
        val size = library.getShort(if (is64Bit) 54 else 42)
        val count = library.getShort(if (is64Bit) 56 else 44)
        val alignments =
            (0 until count)
                .map { offset + it * size }
                .filter { library.getInt(it) == SEGMENT_TO_LOAD }
                .map { if (is64Bit) library.getLong(it + 48) else library.getInt(it + 28).toLong() }
        return alignments.isNotEmpty() && alignments.all { it >= PAGE_SIZE }
    }

    private companion object {
        const val SEGMENT_TO_LOAD = 1
    }
}

/** Checks that the system can map the uncompressed libraries of an APK into pages of 16 KB. */
abstract class CheckApkAlignment : DefaultTask() {
    /** Has the APK. */
    @get:InputDirectory
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val apk: DirectoryProperty

    @get:Internal
    abstract val buildTools: DirectoryProperty

    @get:Inject
    protected abstract val execOperations: ExecOperations

    @TaskAction
    fun check() {
        for (file in apk.asFileTree.filter { it.extension == "apk" }) {
            execOperations.exec {
                commandLine(buildTools.file("zipalign").get(), "-c", "-P", PAGE_SIZE / 1024, "4", file)
            }
        }
    }
}
