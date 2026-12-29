dependencies {
    // The oldest one that it runs on, so that it can't use anything newer
    compileOnly("com.velocitypowered:velocity-api:3.4.0")
    compileOnly(project(":common"))
}

tasks.withType<JavaCompile>().configureEach { options.release = 17 }
