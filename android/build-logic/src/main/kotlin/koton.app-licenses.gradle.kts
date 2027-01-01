import me.yu7400ki.koton.gradle.CollectAppLicenses
import me.yu7400ki.koton.gradle.Pom
import org.gradle.api.artifacts.component.ModuleComponentIdentifier

// Puts the licenses of everything that an app consists of among its assets.

plugins {
    id("com.android.application")
}

val rustWorkspace = layout.settingsDirectory.dir("..")

fun pomsOf(name: String, ids: Provider<List<String>>) = configurations.create(name) {
    isCanBeConsumed = false
    isTransitive = false
    dependencies.addAllLater(ids.map { list -> list.map { project.dependencies.create("$it@pom") } })
}

val runtimeModules = objects.listProperty<String>()
val poms = pomsOf("licensePoms", runtimeModules)
val parentPoms =
    pomsOf("licenseParentPoms", poms.elements.map { files -> files.mapNotNull { Pom(it.asFile).parent }.distinct() })

val collectAppLicenses =
    tasks.register<CollectAppLicenses>("collectAppLicenses") {
        description = "Collects the licenses of everything that the app consists of."
        workspace.set(rustWorkspace)
        manifest.set(rustWorkspace.file("crates/koton-ffi/Cargo.toml"))
        lockFile.set(rustWorkspace.file("Cargo.lock"))
        modules.set(runtimeModules)
        pomFiles.from(poms, parentPoms)
        apacheLicense.set(rustWorkspace.file("LICENSE-APACHE"))
        val licenses = listOf("LICENSE-MIT", "LICENSE-APACHE").map { rustWorkspace.file(it).asFile }
        part("koton", "MIT OR Apache-2.0", *licenses.toTypedArray())
        part("Rust Standard Library", "MIT OR Apache-2.0", licenses.last())
    }

androidComponents {
    onVariants { variant ->
        variant.sources.assets?.addGeneratedSourceDirectory(collectAppLicenses) { it.outputDirectory }
    }
    onVariants(selector().withBuildType("release")) { variant ->
        val libraries =
            variant.runtimeConfiguration.incoming.artifactView { componentFilter { it is ModuleComponentIdentifier } }
        runtimeModules.set(
            libraries.artifacts.resolvedArtifacts.map { artifacts ->
                artifacts.map { "${it.id.componentIdentifier}" }.distinct().sorted()
            }
        )
    }
}
