import me.yu7400ki.koton.gradle.CheckMisuse
import org.jetbrains.kotlin.gradle.tasks.KotlinCompile

// Checks that the compiler rejects the wrong uses of the library in `src/misuse/kotlin`.

plugins {
    base
}

val libs = extensions.getByType<VersionCatalogsExtension>().named("libs")

val misuseCompiler = configurations.dependencyScope("misuseCompiler")
val misuseCompilerClasspath =
    configurations.resolvable("misuseCompilerClasspath") {
        extendsFrom(misuseCompiler.get())
    }

dependencies {
    misuseCompiler(libs.findLibrary("kotlin-compiler").get())
}

val checkMisuse =
    tasks.register<CheckMisuse>("checkMisuse") {
        group = "verification"
        description = "Fails when the compiler accepts a wrong use of the library."
        val compile = tasks.named<KotlinCompile>("compileReleaseKotlin")
        sources.from(fileTree("src/misuse/kotlin"))
        libraries.from(compile.flatMap { it.destinationDirectory }, compile.map { it.libraries })
        compilerClasspath.from(misuseCompilerClasspath)
        languageVersion.set(libs.findVersion("kotlinLanguage").get().requiredVersion)
    }

tasks.named("check") {
    dependsOn(checkMisuse)
}
