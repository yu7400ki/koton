package me.yu7400ki.koton.gradle

import java.io.File
import java.io.OutputStream
import javax.inject.Inject
import org.gradle.api.DefaultTask
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.Internal
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.api.tasks.UntrackedTask
import org.gradle.process.ExecOperations

private val hostOs = System.getProperty("os.name").lowercase()

/** The file name of the native library on the platform of the build. */
val hostLibraryName =
    when {
        "windows" in hostOs -> "koton_ffi.dll"
        "mac" in hostOs -> "libkoton_ffi.dylib"
        else -> "libkoton_ffi.so"
    }

/** A task that runs `cargo` in the Rust workspace. */
abstract class CargoTask : DefaultTask() {
    @get:Internal
    abstract val workspace: DirectoryProperty

    @get:Inject
    protected abstract val execOperations: ExecOperations

    /** The directory for the output of `cargo`, which does not wait for other builds of the workspace. */
    @get:Internal
    protected val targetDirectory: File
        get() = workspace.dir("target/android").get().asFile

    protected fun cargo(
        vararg arguments: String,
        environment: Map<String, String> = emptyMap(),
        output: OutputStream = System.out
    ) {
        execOperations.exec {
            workingDir(workspace)
            environment(environment)
            // The environment can have the key for the signatures, and the build scripts of dependencies can read it.
            this.environment.keys.removeAll { it.startsWith("ORG_GRADLE_PROJECT_") }
            commandLine("cargo", *arguments)
            standardOutput = output
        }
    }
}

/** Builds the native library for each ABI of Android. */
@UntrackedTask(because = "Cargo knows which parts are up to date.")
abstract class BuildNativeLibraries : CargoTask() {
    @get:Internal
    abstract val ndkDirectory: DirectoryProperty

    @get:Internal
    abstract val minSdk: Property<Int>

    /** The name of a profile of Cargo other than `dev`. */
    @get:Internal
    abstract val profile: Property<String>

    /** Has a directory with the library for each ABI. */
    @get:OutputDirectory
    abstract val outputDirectory: DirectoryProperty

    @TaskAction
    fun build() {
        cargo(
            *arrayOf("build", "--package=koton-ffi", "--lib", "--locked"),
            "--profile=${profile.get()}",
            "--target-dir=$targetDirectory",
            *AndroidAbi.entries.map { "--target=${it.target}" }.toTypedArray(),
            environment = AndroidAbi.entries.associate { it.linkerVariable to linkerOf(it).path }
        )
        for (abi in AndroidAbi.entries) {
            val library = targetDirectory.resolve("${abi.target}/${profile.get()}/libkoton_ffi.so")
            library.copyTo(outputDirectory.file("${abi.directory}/libkoton_ffi.so").get().asFile, overwrite = true)
        }
    }

    private fun linkerOf(abi: AndroidAbi): File {
        val toolchains = ndkDirectory.dir("toolchains/llvm/prebuilt").get().asFile
        val binaries = toolchains.listFiles().orEmpty().single().resolve("bin")
        val suffix = if ("windows" in hostOs) ".cmd" else ""
        return binaries.resolve("${abi.compilerPrefix}${minSdk.get()}-clang$suffix")
    }
}

/** An ABI of Android, with the names that Rust and the NDK have for it. */
private enum class AndroidAbi(val directory: String, val target: String, val compilerPrefix: String = target) {
    Arm64("arm64-v8a", "aarch64-linux-android"),
    Arm("armeabi-v7a", "armv7-linux-androideabi", "armv7a-linux-androideabi"),
    X86("x86", "i686-linux-android"),
    X64("x86_64", "x86_64-linux-android")
    ;

    val linkerVariable = "CARGO_TARGET_${target.uppercase().replace('-', '_')}_LINKER"
}

/** Builds the native library for the platform of the build. */
@UntrackedTask(because = "Cargo knows which parts are up to date.")
abstract class BuildHostLibrary : CargoTask() {
    @get:OutputDirectory
    abstract val outputDirectory: DirectoryProperty

    @TaskAction
    fun build() {
        cargo("build", "--package=koton-ffi", "--lib", "--locked", "--target-dir=$targetDirectory")
        val library = targetDirectory.resolve("debug/$hostLibraryName")
        library.copyTo(outputDirectory.file(hostLibraryName).get().asFile, overwrite = true)
    }
}

/** Generates the Kotlin bindings of the native library. */
abstract class GenerateBindings : CargoTask() {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val library: RegularFileProperty

    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val configuration: RegularFileProperty

    /** Has the version of the generator. */
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val lockFile: RegularFileProperty

    @get:OutputDirectory
    abstract val outputDirectory: DirectoryProperty

    @TaskAction
    fun generate() {
        cargo(
            *arrayOf("run", "--package=uniffi-bindgen", "--locked", "--target-dir=$targetDirectory", "--"),
            *arrayOf("generate", "--language=kotlin", "--no-format"),
            "--out-dir=${outputDirectory.get()}",
            library.get().toString()
        )
    }
}
