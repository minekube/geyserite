dependencies {
    // The oldest one that it runs on, so that it can't use anything newer
    compileOnly("io.papermc.paper:paper-api:1.20.6-R0.1-SNAPSHOT")
    compileOnly(project(":common"))
}

tasks.withType<JavaCompile>().configureEach { options.release = 21 }

tasks.named<Jar>("jar") {
    // It uses nothing of the server itself, so Paper has nothing to rename in it
    manifest.attributes("paperweight-mappings-namespace" to "mojang")
}
