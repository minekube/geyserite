pluginManagement {
    repositories {
        maven("https://maven.fabricmc.net/") {
            content { includeGroupAndSubgroups("net.fabricmc") }
        }
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositories {
        mavenCentral()
        maven("https://repo.papermc.io/repository/maven-public/") {
            content {
                includeGroupAndSubgroups("com.velocitypowered")
                includeGroupAndSubgroups("io.papermc")
                includeGroupAndSubgroups("net.md-5")
            }
        }
        maven("https://libraries.minecraft.net/") {
            content { includeGroup("com.mojang") }
        }
    }
}

rootProject.name = "geyserite-plugins"

include("common", "paper", "velocity", "fabric")
