package me.yu7400ki.koton.gradle

import groovy.json.JsonOutput
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.provider.ListProperty
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.Nested
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.w3c.dom.Element

/**
 * Collects the licenses of everything that an app with koton consists of.
 *
 * The file `licenses/index.json` of [outputDirectory] has an object for each name with each of its licenses. The object
 * has the parts with this name and this license, and the name of the file next to it with the text of the license.
 */
abstract class CollectAppLicenses : CrateTask() {
    /** The `group:name:version` of the libraries for Android and Java. */
    @get:Input
    abstract val modules: ListProperty<String>

    /** The POMs of [modules] and the parents of these POMs. */
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NAME_ONLY)
    abstract val pomFiles: ConfigurableFileCollection

    /** The text for the libraries under the Apache License 2.0. */
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val apacheLicense: RegularFileProperty

    /** What is neither a library nor a crate. */
    @get:Nested
    abstract val others: ListProperty<LicensedPart>

    @get:OutputDirectory
    abstract val outputDirectory: DirectoryProperty

    /** Adds a part whose license is in [files]. */
    fun part(name: String, license: String, vararg files: File) =
        others.add(LicensedPart(name, license, files.toList()))

    @TaskAction
    fun collect() {
        val parts = others.get().map { Part(it.name, it.license, it.files.map(File::readText), it.name) }
        val all =
            (parts + partsOfModules() + cratesOfLibrary().map { it.toPart() })
                .groupBy { it.name to it.license }
                .toSortedMap(compareBy(String.CASE_INSENSITIVE_ORDER) { (name, license) -> "$name $license" })
        val directory = outputDirectory.dir("licenses").get().asFile
        directory.deleteRecursively()
        directory.mkdirs()
        val files = LinkedHashMap<String, String>()
        val index = all.map { (key, parts) ->
            val (name, license) = key
            val texts = parts.flatMap { it.texts }.map { it.replace("\r\n", "\n").trim('\n') }.distinct()
            check(texts.isNotEmpty() && texts.all { it.isNotBlank() }) { "$name has no license text." }
            val text = texts.joinToString("\n\n${"-".repeat(40)}\n\n")
            mapOf(
                "name" to name,
                "license" to license,
                "parts" to parts.map { it.id },
                "file" to files.getOrPut(text) { "${files.size}.txt" }
            )
        }
        files.forEach { (text, file) -> directory.resolve(file).writeText(text) }
        directory.resolve("index.json").writeText(JsonOutput.toJson(index))
    }

    private class Part(val name: String, val license: String, val texts: List<String>, val id: String)

    private fun Crate.toPart() = Part(name, license, licenseTexts(), "$name $version")

    private fun partsOfModules(): List<Part> {
        val poms = pomFiles.files.map(::Pom).associateBy { it.id }
        return modules.get().map { id ->
            val pom = checkNotNull(poms[id]) { "$id has no POM." }
            val chain = generateSequence(pom) { it.parent?.let(poms::get) }
            val licenses = chain.map { it.licenses }.firstOrNull { it.isNotEmpty() }
            checkNotNull(licenses) { "The POM of $id names no license." }
            // A library under one of several licenses is used under the Apache License.
            check(APACHE in licenses) { "There is no text of $licenses, the license of $id." }
            Part(nameOf(pom), licenses.joinToString(" OR "), listOf(apacheLicense.get().asFile.readText()), id)
        }
    }

    /** Returns one name for all libraries of a group of AndroidX, whose own names say little without the group. */
    private fun nameOf(pom: Pom): String {
        val words = pom.id.substringBefore(':').split('.')
        if (words.first() != "androidx") return pom.name
        return "AndroidX " +
            words.drop(1).joinToString(" ") { word ->
                if (word.length < 3) word.uppercase() else word.replaceFirstChar(Char::uppercase)
            }
    }

    private companion object {
        const val APACHE = "Apache-2.0"
    }
}

/** A part of an app with its license, whose texts are in [files]. */
class LicensedPart(
    @get:Input val name: String,
    @get:Input val license: String,
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NONE)
    val files: List<File>
)

/** What a POM says about a library. [parent] is the `group:name:version` of the POM that has what this one lacks. */
class Pom(file: File) {
    private val root = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(file).documentElement
    private val parentElement = root.child("parent")

    val parent = parentElement?.run { "${valueOf("groupId")}:${valueOf("artifactId")}:${valueOf("version")}" }
    val id =
        listOf("groupId", "artifactId", "version").joinToString(":") {
            root.valueOf(it) ?: parentElement!!.valueOf(it)!!
        }
    val name = root.valueOf("name") ?: id.split(':')[1]

    /** The names of the licenses, any of which the user can choose. */
    val licenses =
        root.child("licenses")?.children("license").orEmpty().map { license ->
            val isApache = "apache.org/licenses/LICENSE-2.0" in license.valueOf("url").orEmpty()
            if (isApache) "Apache-2.0" else license.valueOf("name")!!
        }

    private fun Element.children(name: String) =
        (0 until childNodes.length).map(childNodes::item).filterIsInstance<Element>().filter { it.tagName == name }

    private fun Element.child(name: String) = children(name).singleOrNull()

    private fun Element.valueOf(name: String) = child(name)?.textContent?.trim()
}
