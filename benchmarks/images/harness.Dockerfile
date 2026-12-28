# The simulated players and their Java servers. Build it from the root of the repository.
#   --target scenes has the players of the scenarios in tests/live instead, with every proxy that scenes.ts compares
ARG RUST=rust:1.100-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d
FROM ${RUST} AS source
WORKDIR /build
COPY . .
ARG CARGO_BUILD_JOBS=2

FROM source AS build
# In a folder of its own, as the Dockerfile of the repository has other flags, with which all is built again
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,id=geybench-harness,target=/build/target \
    cargo test --locked --release -p geyserite-test-harness --test memory --no-run --message-format=json-render-diagnostics > /tmp/messages \
    && install -D "$(grep -o '"executable":"[^"]*/memory-[^"]*"' /tmp/messages | cut -d'"' -f4)" /out/harness

FROM source AS build-scenes
# Nobody measures these players, so they don't need the slow build
ENV CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,id=geybench-scenes,target=/build/target \
    cargo test --locked --release -p geyserite-test-harness --test live --no-run --message-format=json-render-diagnostics > /tmp/messages \
    && install -D "$(grep -o '"executable":"[^"]*/live-[^"]*"' /tmp/messages | cut -d'"' -f4)" /out/live

# Only `docker` itself, with which the scenarios ask the Paper server for its log and give it files
FROM docker:29-cli@sha256:cc8dfc3346c62e18fef4a763004e6a4a09edbe23c2796b5a531bc416fea27439 AS docker

FROM eclipse-temurin:25-jre@sha256:daac5882d913911e9e6a8636545b89fa774963a97a2f18f57825d288246ff15a AS scenes
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends procps && rm -rf /var/lib/apt/lists/*
COPY --from=docker /usr/local/bin/docker /usr/local/bin/docker
COPY --from=build-scenes /out/live /live
COPY --from=build-scenes /build/crates /build/crates
COPY --from=build-scenes /build/resources /build/resources
# Where the scenarios write
RUN mkdir -p /build/target/tmp
WORKDIR /build

FROM debian:bookworm-slim
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends iproute2 && rm -rf /var/lib/apt/lists/*
COPY --from=build /out/harness /harness
# It reads the tables and palettes of blocks from there
COPY --from=build /build/crates /build/crates
COPY --from=build /build/resources /build/resources
