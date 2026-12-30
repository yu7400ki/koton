package me.yu7400ki.koton.gradle

import org.gradle.api.DefaultTask
import org.gradle.api.GradleException
import org.gradle.api.artifacts.result.ResolvedComponentResult
import org.gradle.api.artifacts.result.ResolvedDependencyResult
import org.gradle.api.provider.ListProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.TaskAction

/** Checks that [library] does not depend on a module of [forbiddenGroups], directly or through others. */
abstract class CheckDependencies : DefaultTask() {
    @get:Input
    abstract val library: Property<ResolvedComponentResult>

    @get:Input
    abstract val forbiddenGroups: ListProperty<String>

    @TaskAction
    fun check() {
        val components = mutableSetOf(library.get())
        val waiting = ArrayDeque(components)
        while (waiting.isNotEmpty()) {
            val dependencies = waiting.removeFirst().dependencies.filterIsInstance<ResolvedDependencyResult>()
            for (dependency in dependencies) {
                if (components.add(dependency.selected)) waiting += dependency.selected
            }
        }
        val found = components.mapNotNull { it.moduleVersion }.filter { it.group in forbiddenGroups.get() }
        if (found.isNotEmpty()) throw GradleException("The library depends on ${found.joinToString()}.")
    }
}
