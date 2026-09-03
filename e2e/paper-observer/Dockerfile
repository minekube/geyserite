FROM maven:3.9-eclipse-temurin-21 AS build
WORKDIR /src
COPY pom.xml ./
RUN mvn -q -DskipTests dependency:go-offline
COPY src ./src
RUN mvn -q -DskipTests package

# Minecraft 26.1+ (including the Java protocol revision this tree speaks)
# requires Java 25. Docker supplies it when the host has no compatible JRE.
FROM itzg/minecraft-server:java25
# Docker initialises a fresh named /data volume from this image layer, so the
# plugin is present before Paper scans plugins without runtime download hooks.
COPY --chown=1000:1000 --from=build /src/target/geyserite-e2e-observer.jar /data/plugins/geyserite-e2e-observer.jar
