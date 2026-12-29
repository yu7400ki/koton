import com.android.build.api.artifact.SingleArtifact
import me.yu7400ki.koton.gradle.BuildHostLibrary
import me.yu7400ki.koton.gradle.BuildNativeLibraries
import me.yu7400ki.koton.gradle.CargoTask
import me.yu7400ki.koton.gradle.CheckAar
import me.yu7400ki.koton.gradle.CollectLicenses
import me.yu7400ki.koton.gradle.GenerateBindings
import me.yu7400ki.koton.gradle.hostLibraryName

// Builds the native library of koton for a library for Android, and generates its bindings.

plugins {
    id("koton.android-library")
}

val libs = extensions.getByType<VersionCatalogsExtension>().named("libs")

val rustWorkspace = layout.settingsDirectory.dir("..")
val generated = layout.buildDirectory.dir("generated/koton")

android {
    ndkVersion = libs.findVersion("ndk").get().requiredVersion
}

tasks.withType<CargoTask>().configureEach {
    group = "rust"
    workspace.set(rustWorkspace)
}

val buildHostLibrary =
    tasks.register<BuildHostLibrary>("buildHostLibrary") {
        description = "Builds the native library for the platform of the build."
        outputDirectory.set(generated.map { it.dir("host") })
    }

val generateBindings =
    tasks.register<GenerateBindings>("generateBindings") {
        description = "Generates the Kotlin bindings of the native library."
        library.set(buildHostLibrary.flatMap { it.outputDirectory.file(hostLibraryName) })
        configuration.set(rustWorkspace.file("crates/koton-ffi/uniffi.toml"))
        lockFile.set(rustWorkspace.file("Cargo.lock"))
    }

val collectLicenses =
    tasks.register<CollectLicenses>("collectLicenses") {
        description = "Collects the licenses of the crates that the native library consists of."
        manifest.set(rustWorkspace.file("crates/koton-ffi/Cargo.toml"))
        lockFile.set(rustWorkspace.file("Cargo.lock"))
    }

androidComponents {
    onVariants { variant ->
        val buildNativeLibraries =
            tasks.register<BuildNativeLibraries>(variant.computeTaskName("build", "nativeLibraries")) {
                description = "Builds the native library of the variant ${variant.name} for each ABI of Android."
                ndkDirectory.set(sdkComponents.ndkDirectory)
                minSdk.set(variant.minSdk.apiLevel)
                profile.set(if (variant.buildType == "release") "dist" else "release")
            }
        variant.sources.jniLibs?.addGeneratedSourceDirectory(buildNativeLibraries) { it.outputDirectory }
        variant.sources.kotlin?.addGeneratedSourceDirectory(generateBindings) { it.outputDirectory }
        variant.sources.resources?.addGeneratedSourceDirectory(collectLicenses) { it.outputDirectory }
    }
    onVariants(selector().withBuildType("release")) { variant ->
        val checkAar =
            tasks.register<CheckAar>("checkAar") {
                group = "verification"
                description = "Checks the native libraries, the rules for R8, and the metadata of the AAR."
                aar.set(variant.artifacts.get(SingleArtifact.AAR))
                val artifacts = variant.runtimeConfiguration.incoming.artifacts.artifactFiles
                dependencies.from(artifacts.filter { it.extension == "aar" })
                minCompileSdk.set(libs.findVersion("compileSdk").get().requiredVersion)
            }
        tasks.named("check") {
            dependsOn(checkAar)
        }
    }
}

// The unit tests run on the platform of the build.
tasks.withType<Test>().configureEach {
    inputs.files(buildHostLibrary).withPropertyName("hostLibrary").withPathSensitivity(PathSensitivity.NAME_ONLY)
    systemProperty("jna.library.path", generated.get().dir("host").asFile.path)
    // The bindings release memory with the cleaner of the system from API level 34. That of Robolectric is this one.
    jvmArgs("--add-exports=java.base/jdk.internal.ref=ALL-UNNAMED")
}
