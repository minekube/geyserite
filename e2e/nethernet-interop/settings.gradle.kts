rootProject.name = "nethernet-interop"

// The real Java implementation, a checkout of CloudburstMC/Network. See run.sh.
includeBuild(System.getenv("NETWORK_DIR") ?: "/java/network") {
    dependencySubstitution {
        substitute(module("org.cloudburstmc.netty:transport-nethernet")).using(project(":transport-nethernet"))
    }
}
