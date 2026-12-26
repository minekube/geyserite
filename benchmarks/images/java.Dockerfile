# The original Geyser Standalone as it is downloaded, on a current JRE with long-term support
FROM eclipse-temurin:25-jre@sha256:daac5882d913911e9e6a8636545b89fa774963a97a2f18f57825d288246ff15a
ADD --chmod=644 --checksum=sha256:4bf5b58ff1b56508c1df0059f2954d31611305d7f7ca622cbb28bc578206c2be \
  https://download.geysermc.org/v2/projects/geyser/versions/2.13.0/builds/1354/downloads/standalone /opt/geyser.jar
RUN install -d -o 65532 -g 65532 /data
USER 65532
WORKDIR /data
VOLUME /data
ENTRYPOINT ["java"]
