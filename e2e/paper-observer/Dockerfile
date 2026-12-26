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
# Paper follows geyserite_protocol_java::MINECRAFT_VERSION, as the proxy joins no other version.
# These are fixed build inputs. Docker verifies the digest before accepting the
# remote bytes, so neither URL/digest pair is a caller-controlled build arg.
ADD --checksum=sha256:4fe63c65668d856c61fb827bdeaaad4388b3ef42a5ee7be0b49bf7aebe0dc52d \
  https://fill-data.papermc.io/v1/objects/4fe63c65668d856c61fb827bdeaaad4388b3ef42a5ee7be0b49bf7aebe0dc52d/paper-26.4.1-90.jar \
  /opt/geyserite-e2e/paper.jar
ADD --checksum=sha256:139e2cf7fbe5cc58f2533c1fc560395cbf1b7cd304667c6b19537e1486c628f1 \
  https://download.geysermc.org/v2/projects/floodgate/versions/2.2.5/builds/143/downloads/spigot \
  /opt/geyserite-e2e/plugins/floodgate-spigot.jar
COPY --from=build /src/target/geyserite-e2e-observer.jar /opt/geyserite-e2e/plugins/geyserite-e2e-observer.jar
COPY entrypoint.sh /usr/local/bin/geyserite-e2e-paper
RUN chmod 0555 /usr/local/bin/geyserite-e2e-paper
WORKDIR /data
ENTRYPOINT ["/usr/local/bin/geyserite-e2e-paper"]
