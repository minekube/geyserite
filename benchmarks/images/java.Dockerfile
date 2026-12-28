# The original Geyser Standalone as it is downloaded, on a current JRE with long-term support. systems.ts says which build.
FROM eclipse-temurin:25-jre@sha256:daac5882d913911e9e6a8636545b89fa774963a97a2f18f57825d288246ff15a
ARG URL SHA256
ADD --chmod=644 --checksum=sha256:${SHA256} ${URL} /opt/geyser.jar
RUN install -d -o 65532 -g 65532 /data
USER 65532
WORKDIR /data
VOLUME /data
ENTRYPOINT ["java"]
