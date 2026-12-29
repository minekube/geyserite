plugins {
    id("net.fabricmc.fabric-loom") version "1.20.2"
}

dependencies {
    minecraft("com.mojang:minecraft:26.4.1")
    implementation("net.fabricmc:fabric-loader:0.20.1")
    implementation("net.fabricmc.fabric-api:fabric-api:0.170.1+26.4.1")
    compileOnly(project(":common"))
}

// What this Minecraft runs on
tasks.withType<JavaCompile>().configureEach { options.release = 25 }
