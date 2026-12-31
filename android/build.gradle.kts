import me.yu7400ki.koton.gradle.CentralBundle

plugins {
    id("koton.ktlint")
}

val staging = layout.buildDirectory.dir("staging")

val deleteStaging =
    tasks.register<Delete>("deleteStaging") {
        description = "Deletes the libraries of an earlier bundle."
        delete(staging)
    }

tasks.register<CentralBundle>("centralBundle") {
    group = "publishing"
    description = "Packs the signed libraries for an upload to Maven Central by hand."
    dependsOn(deleteStaging)
    val libraries = subprojects.filter { it.name.startsWith("koton-") }
    dependsOn(libraries.map { "${it.path}:publishReleasePublicationToStagingRepository" })
    from(staging)
    // Maven Central writes the lists of the versions itself.
    exclude("**/maven-metadata.xml*")
    archiveBaseName.set("koton-central")
    archiveVersion.set(project.version.toString())
    destinationDirectory.set(layout.buildDirectory.dir("central"))
}

tasks.named("check") {
    dependsOn(gradle.includedBuild("build-logic").task(":check"))
}
