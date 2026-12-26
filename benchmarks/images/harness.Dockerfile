# The simulated players and their Java servers. Build it from the root of the repository.
FROM rust:1.96-bookworm AS build
WORKDIR /build
COPY . .
ARG CARGO_BUILD_JOBS=2
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/build/target \
    cargo test --locked --release -p geyserite-test-harness --test memory --no-run --message-format=json-render-diagnostics > /tmp/messages \
    && install -D "$(grep -o '"executable":"[^"]*/memory-[^"]*"' /tmp/messages | cut -d'"' -f4)" /out/harness

FROM debian:bookworm-slim
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends iproute2 && rm -rf /var/lib/apt/lists/*
COPY --from=build /out/harness /harness
# It reads the tables and palettes of blocks from there
COPY --from=build /build/crates /build/crates
COPY --from=build /build/resources /build/resources
