import java.security.MessageDigest

plugins {
    `java-library`
}

dependencies {
    testImplementation(platform("org.junit:junit-bom:6.1.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    // What the oldest Paper and Velocity that this is for run on
    options.release = 17
}

/** Writes which programs belong to this version, so that a plugin never runs another file. */
abstract class PinPrograms : DefaultTask() {
    @get:Input
    abstract val version: Property<String>

    /** With the programs under the names they have in a release. */
    @get:InputDirectory
    @get:Optional
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val programs: DirectoryProperty

    @get:OutputDirectory
    abstract val output: DirectoryProperty

    @TaskAction
    fun write() {
        val lines = mutableListOf("version=${version.get()}")
        val name = Regex("geyserite-((?:linux|darwin|windows)-[a-z0-9-]+)(?:\\.exe)?")
        for (file in programs.orNull?.asFile?.listFiles().orEmpty().sortedBy { it.name }) {
            val target = name.matchEntire(file.name)?.groupValues?.get(1) ?: continue
            val sum = MessageDigest.getInstance("SHA-256")
            file.inputStream().use { input ->
                val buffer = ByteArray(1 shl 16)
                generateSequence { input.read(buffer).takeIf { it >= 0 } }.forEach { sum.update(buffer, 0, it) }
            }
            lines += "$target.sha256=${sum.digest().joinToString("") { "%02x".format(it) }}"
            lines += "$target.size=${file.length()}"
        }
        output.file("com/minekube/geyserite/programs.properties").get().asFile.apply {
            parentFile.mkdirs()
            writeText(lines.joinToString("\n", postfix = "\n"))
        }
    }
}

val pinPrograms = tasks.register<PinPrograms>("pinPrograms") {
    version = project.version.toString()
    programs = layout.dir(providers.gradleProperty("programs").map { rootDir.resolve(it) })
    output = layout.buildDirectory.dir("generated/programs")
}
sourceSets.main { resources.srcDir(pinPrograms) }

tasks.test {
    useJUnitPlatform()
    // One of them starts the real program, if there is one
    val program = providers.environmentVariable("GEYSERITE_BIN")
    inputs.property("program", program).optional(true)
}
