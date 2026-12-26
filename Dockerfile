# syntax=docker/dockerfile:1

FROM rust:1.96-bookworm AS build
WORKDIR /build
COPY . .
# For /geyser version and dumps, as the repository itself is not here
ARG GEYSERITE_BRANCH GEYSERITE_COMMIT GEYSERITE_BUILD_NUMBER
# How many processors to use, all of them by default
ARG CARGO_BUILD_JOBS
# For an ARM kernel with pages of more than 4 KiB, see .cargo/config.toml
ARG AARCH64_UNKNOWN_LINUX_GNU_JEMALLOC_SYS_WITH_LG_PAGE
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/build/target \
    if [ -z "$CARGO_BUILD_JOBS" ]; then unset CARGO_BUILD_JOBS; fi \
    # The functions that run lie next to each other, see tools/function-order/ordering-cc.sh
    && export RUSTFLAGS="-C symbol-mangling-version=v0" \
    && export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=/build/tools/function-order/ordering-cc.sh \
    && export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=/build/tools/function-order/ordering-cc.sh \
    && cargo build --locked --release -p geyserite-standalone \
    && { cat target/release/deps/geyserite-*.function-order || true; } \
    # Small images do not have these libraries, also the ones that only take the binary
    && ! readelf -d target/release/geyserite | grep -E 'NEEDED.*(ssl|crypto|lzma|bz2|zstd|stdc)' \
    && install -D target/release/geyserite /image/usr/local/bin/geyserite \
    && install -d -o 65532 -g 65532 /image/data

# Has glibc, time zones and certificates, but no shell. Runs as the user 65532
FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /image /
# The config and everything else that Geyserite writes
WORKDIR /data
VOLUME /data
EXPOSE 19132/tcp 19132/udp
HEALTHCHECK --interval=30s --timeout=5s --start-period=30s CMD ["geyserite", "--health"]
ENTRYPOINT ["geyserite"]
