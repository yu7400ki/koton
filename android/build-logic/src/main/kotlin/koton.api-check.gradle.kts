import kotlinx.validation.KotlinApiBuildTask
import kotlinx.validation.KotlinApiCompareTask
import org.jetbrains.kotlin.gradle.tasks.KotlinCompile

// The plugin of the binary compatibility validator configures only projects that apply the Kotlin plugin for Android,
// which the Android Gradle plugin replaces with its own Kotlin support. This registers the tasks for such projects.

plugins {
    base
}

val libs = extensions.getByType<VersionCatalogsExtension>().named("libs")

val apiReader = configurations.dependencyScope("apiReader")
val apiReaderClasspath =
    configurations.resolvable("apiReaderClasspath") {
        extendsFrom(apiReader.get())
    }

dependencies {
    apiReader(libs.findLibrary("asm-tree").get())
    apiReader(libs.findLibrary("kotlin-metadata").get())
}

val apiFile = layout.projectDirectory.file("api/${project.name}.api")

val apiBuild =
    tasks.register<KotlinApiBuildTask>("apiBuild") {
        description = "Lists the public API of the release build."
        val classes = tasks.named<KotlinCompile>("compileReleaseKotlin").flatMap { it.destinationDirectory }
        inputClassesDirs.from(classes)
        // The Compose compiler keeps lambdas in classes that are public only in the bytecode.
        ignoredClasses.set(
            classes.map { directory ->
                directory.asFileTree
                    .matching { include("**/ComposableSingletons\$*.class") }
                    .files
                    .map { it.relativeTo(directory.asFile).invariantSeparatorsPath.removeSuffix(".class") }
                    .map { it.replace('/', '.') }
            }
        )
        outputApiFile.set(layout.buildDirectory.file("api/${project.name}.api"))
        runtimeClasspath.from(apiReaderClasspath)
    }

val apiCheck =
    tasks.register<KotlinApiCompareTask>("apiCheck") {
        group = "verification"
        description = "Fails when the public API differs from the list in the api directory."
        projectApiFile.set(apiFile)
        generatedApiFile.set(apiBuild.flatMap { it.outputApiFile })
        mustRunAfter("apiDump")
    }

tasks.register<Copy>("apiDump") {
    group = "verification"
    description = "Writes the public API to the list in the api directory."
    from(apiBuild)
    into(apiFile.asFile.parentFile)
}

tasks.named("check") {
    dependsOn(apiCheck)
}
