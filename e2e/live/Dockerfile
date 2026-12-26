# The Paper server of the live scenarios, with Floodgate and our own small plugin.
FROM eclipse-temurin:25-jdk@sha256:a3004be8af9de358fb952d3535a3c3475d16d32430b9dff29f91a6fb8f9c8677 AS plugin
WORKDIR /plugin
# The API of the server and what our plugin uses of it. The build is the one in docker-compose.yml.
ADD --checksum=sha256:1f24b580f227d4d8fd4c5c80534b497ae8c3a45f2c750a110d0850a796f0b2b3 \
  https://repo.papermc.io/repository/maven-public/io/papermc/paper/paper-api/26.4.1.build.90-beta/paper-api-26.4.1.build.90-beta.jar jars/paper.jar
ADD --checksum=sha256:7e52fe7190be3e87b3b3f71712cfa12315fcd27109f302a7b440c12f01fae827 \
  https://repo1.maven.org/maven2/net/kyori/adventure-api/5.2.0/adventure-api-5.2.0.jar jars/adventure.jar
ADD --checksum=sha256:0184d173200e2eef8fbc791f622d1d58fd459f8930c616b5a4fe79e83eda6c55 \
  https://repo1.maven.org/maven2/net/kyori/adventure-key/5.2.0/adventure-key-5.2.0.jar jars/adventure-key.jar
ADD --checksum=sha256:139e2cf7fbe5cc58f2533c1fc560395cbf1b7cd304667c6b19537e1486c628f1 \
  https://download.geysermc.org/v2/projects/floodgate/versions/2.2.5/builds/143/downloads/spigot jars/floodgate.jar
COPY LivePlugin.java plugin.yml ./
RUN javac -nowarn -cp 'jars/*' -d classes LivePlugin.java \
  && jar --create --file jars/live.jar plugin.yml -C classes . \
  && install -D -m 644 -t plugins jars/live.jar jars/floodgate.jar

FROM itzg/minecraft-server:java25
# The start script copies them into the server
COPY --from=plugin /plugin/plugins /plugins
