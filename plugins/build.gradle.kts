// The version is that of the program, which release-please keeps in Cargo.toml. There is nothing to change here.
val cargo = providers.fileContents(layout.projectDirectory.file("../Cargo.toml")).asText
val released = cargo.map { text ->
    val table = text.substringAfter("[workspace.package]").substringBefore("\n[")
    Regex("(?m)^version = \"([^\"]+)\"").find(table)?.groupValues?.get(1) ?: error("Cargo.toml has no version")
}

subprojects {
    apply(plugin = "java")

    group = "com.minekube.geyserite"
    version = released.get()

    tasks.withType<JavaCompile>().configureEach {
        options.encoding = "UTF-8"
        options.compilerArgs.addAll(listOf("-Xlint:all,-processing,-classfile", "-Werror"))
    }

    // The same files make the same jar, on every machine
    tasks.withType<AbstractArchiveTask>().configureEach {
        isPreserveFileTimestamps = false
        isReproducibleFileOrder = true
        filePermissions { unix("644") }
        dirPermissions { unix("755") }
    }

    tasks.withType<ProcessResources>().configureEach {
        val version = version.toString()
        inputs.property("version", version)
        filesMatching(listOf("plugin.yml", "velocity-plugin.json", "fabric.mod.json")) { expand("version" to version) }
    }
}

// What a server needs is one file, so what they share is copied into each of them
configure(listOf(project(":paper"), project(":velocity"), project(":fabric"))) {
    evaluationDependsOn(":common")
    val common = project(":common").extensions.getByType<SourceSetContainer>()["main"].output

    tasks.named<Jar>("jar") {
        archiveFileName = "geyserite-${project.name}.jar"
        from(common)
        from(rootProject.layout.projectDirectory.file("../LICENSE")) { into("META-INF") }
    }
}

tasks.register<Sync>("dist") {
    description = "Puts the three plugins into build/dist"
    from(listOf("paper", "velocity", "fabric").map { project(":$it").tasks.named("jar") })
    into(layout.buildDirectory.dir("dist"))
}
