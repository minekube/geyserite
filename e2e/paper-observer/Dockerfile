FROM maven:3.9-eclipse-temurin-25@sha256:d67198007bb4441b07d45587320f83154de80ece3608f80408ef14c6ea847753 AS build
WORKDIR /src
COPY pom.xml maven-dependencies.sha256 verify-maven-lock.sh marker-clock-test.sh ./
# Resolve in an empty cache, verify every resolved immutable artifact against
# the committed lock, then compile offline. The runtime proof never executes
# Maven or resolves an artifact.
RUN mvn --batch-mode --no-transfer-progress -q -DskipTests -Dmaven.repo.local=/maven-repo dependency:go-offline \
 && /src/verify-maven-lock.sh /maven-repo /src/maven-dependencies.sha256
COPY src ./src
RUN sh /src/marker-clock-test.sh \
 && mvn --offline --batch-mode --no-transfer-progress -q -DskipTests -Dmaven.repo.local=/maven-repo package

# Minecraft 26.1+ (including the Java protocol revision this tree speaks)
# requires Java 25. Docker supplies it when the host has no compatible JRE.
FROM eclipse-temurin:25-jre@sha256:f9e65324a37f28209ce7dd0e5149a7aa954520ed936fb87813cf6ded2400a112
RUN mkdir -p /opt/geyserite-e2e/plugins /data
# These are fixed build inputs. Docker verifies the digest before accepting the
# remote bytes, so neither URL/digest pair is a caller-controlled build arg.
ADD --checksum=sha256:0de30efb024bc8b83c9c7d507d11802897ad8056b6110ec09fe1a91d126ccb54 \
  https://fill-data.papermc.io/v1/objects/0de30efb024bc8b83c9c7d507d11802897ad8056b6110ec09fe1a91d126ccb54/paper-26.2-121.jar \
  /opt/geyserite-e2e/paper.jar
ADD --checksum=sha256:9f436c42ffd8b1091a437d7a4e16f82181b9d5314f8b1732dfa9d5a4fffb19fe \
  https://download.geysermc.org/v2/projects/floodgate/versions/2.2.5/builds/140/downloads/spigot \
  /opt/geyserite-e2e/plugins/floodgate-spigot.jar
COPY --from=build /src/target/geyserite-e2e-observer.jar /opt/geyserite-e2e/plugins/geyserite-e2e-observer.jar
COPY entrypoint.sh /usr/local/bin/geyserite-e2e-paper
RUN chmod 0555 /usr/local/bin/geyserite-e2e-paper
WORKDIR /data
ENTRYPOINT ["/usr/local/bin/geyserite-e2e-paper"]
