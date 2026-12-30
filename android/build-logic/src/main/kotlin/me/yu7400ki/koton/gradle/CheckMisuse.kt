package me.yu7400ki.koton.gradle

import java.io.ByteArrayOutputStream
import javax.inject.Inject
import org.gradle.api.DefaultTask
import org.gradle.api.GradleException
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.provider.Property
import org.gradle.api.tasks.CacheableTask
import org.gradle.api.tasks.Classpath
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.process.ExecOperations

/**
 * Compiles each source on its own, and checks that the compiler reports exactly the errors that the source names.
 * A line with an error ends in `// error: ` and the name of the error.
 */
@CacheableTask
abstract class CheckMisuse : DefaultTask() {
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val sources: ConfigurableFileCollection

    @get:Classpath
    abstract val libraries: ConfigurableFileCollection

    @get:Classpath
    abstract val compilerClasspath: ConfigurableFileCollection

    @get:Input
    abstract val languageVersion: Property<String>

    @get:Inject
    abstract val execOperations: ExecOperations

    init {
        // The task has no result besides its success.
        outputs.upToDateWhen { true }
    }

    @TaskAction
    fun check() {
        if (sources.isEmpty) {
            throw GradleException("There are no sources to check.")
        }
        for (source in sources) {
            val expected =
                source.readLines().withIndex().mapNotNull { (index, line) ->
                    line.substringAfter(MARKER, "").trim().ifEmpty { null }?.let { index + 1 to it }
                }
            val output = compile(source.path)
            val actual =
                ERROR.findAll(output).map { it.groupValues[1].toInt() to it.groupValues[2] }.toList()
            if (expected.isEmpty() || actual.sortedBy { it.first } != expected) {
                throw GradleException("$source has the errors $actual instead of $expected.\n$output")
            }
        }
    }

    private fun compile(source: String): String {
        val output = ByteArrayOutputStream()
        execOperations.javaexec {
            classpath = compilerClasspath
            mainClass.set("org.jetbrains.kotlin.cli.jvm.K2JVMCompiler")
            args(source, "-classpath", libraries.asPath, "-d", temporaryDir.path)
            args("-no-stdlib", "-no-reflect", "-Xrender-internal-diagnostic-names")
            args("-language-version", languageVersion.get(), "-api-version", languageVersion.get())
            errorOutput = output
            isIgnoreExitValue = true
        }
        return output.toString(Charsets.UTF_8)
    }

    private companion object {
        const val MARKER = "// error: "
        val ERROR = Regex("""\.kt:(\d+):\d+: error: (?:\[(\w+)])?""")
    }
}
