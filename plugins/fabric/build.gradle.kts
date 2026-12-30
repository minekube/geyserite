plugins {
    id("net.fabricmc.fabric-loom") version "1.20.2"
}

dependencies {
    minecraft("com.mojang:minecraft:26.4.1")
    implementation("net.fabricmc:fabric-loader:0.20.1")
    implementation("net.fabricmc.fabric-api:fabric-api:0.170.1+26.4.1")
    compileOnly(project(":common"))
    testImplementation(platform("org.junit:junit-bom:6.1.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

// What this Minecraft runs on
tasks.withType<JavaCompile>().configureEach { options.release = 25 }

tasks.test {
    useJUnitPlatform()
    // The game writes its log where it runs
    workingDir = temporaryDir
}
