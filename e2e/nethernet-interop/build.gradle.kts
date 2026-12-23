plugins {
    application
}

repositories {
    mavenCentral()
    maven("https://repo.opencollab.dev/main")
}

dependencies {
    implementation("org.cloudburstmc.netty:transport-nethernet")
    implementation("org.bitbucket.b_c:jose4j:0.9.6")
    runtimeOnly("dev.opencollab:libdatachannel-java-arch-detect:0.24.6.0-20261211.180842-17")
    runtimeOnly("org.slf4j:slf4j-simple:2.0.17")
}

application {
    mainClass.set("interop.InteropClient")
}
