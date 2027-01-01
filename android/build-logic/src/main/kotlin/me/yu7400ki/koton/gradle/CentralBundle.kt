package me.yu7400ki.koton.gradle

import org.gradle.api.GradleException
import org.gradle.api.tasks.bundling.Zip

/** Packs a Maven repository, and fails when a file of it lacks the signature that Maven Central requires. */
abstract class CentralBundle : Zip() {
    override fun copy() {
        val files = source.files
        val unsigned = files.filter {
            it.extension in setOf("aar", "jar", "module", "pom") &&
                !it.resolveSibling("${it.name}.asc").exists()
        }
        if (files.isEmpty()) throw GradleException("There are no libraries to pack.")
        if (unsigned.isNotEmpty()) {
            throw GradleException(
                "These files have no signature: ${unsigned.joinToString { it.name }}. " +
                    "The build signs them with the Gradle properties signingKey and signingPassword."
            )
        }
        super.copy()
    }
}
