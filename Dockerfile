# syntax=docker/dockerfile:1

# The image only has to be Debian 12 with rustup, which installs the Rust of rust-toolchain.toml if this is another one
FROM rust:1.100-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d AS build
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
    && tools/function-order/build.sh -p geyserite-health \
    # Small images do not have these libraries, also the ones that only take the binary
    && ! readelf -d target/release/geyserite target/release/geyserite-health | grep -E 'NEEDED.*(ssl|crypto|lzma|bz2|zstd|stdc)' \
    && install -D --strip -t /image/usr/local/bin target/release/geyserite-health \
    && install -d /symbols \
    && objcopy --only-keep-debug target/release/geyserite /symbols/geyserite.debug \
    && objcopy --strip-all --add-gnu-debuglink=/symbols/geyserite.debug target/release/geyserite /image/usr/local/bin/geyserite \
    # Who passes the program on has to pass them on as well
    && install -d /image/usr/share/doc/geyserite \
    && tools/licenses.sh > /image/usr/share/doc/geyserite/licenses.txt \
    && install -d -o 65532 -g 65532 /image/data

# The names of the functions, a quarter of the program. Profiles and backtraces have them if this file is next to it:
# docker build --target symbols --output . .
FROM scratch AS symbols
COPY --from=build /symbols /

# Has glibc, time zones and certificates, but no shell. Runs as the user 65532
FROM gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f
COPY --from=build /image /
# The config and everything else that Geyserite writes
WORKDIR /data
VOLUME /data
EXPOSE 19132/tcp 19132/udp
# Not "geyserite --health", as that starts a second Geyserite within the memory limit of the first
HEALTHCHECK --interval=30s --timeout=5s --start-period=30s CMD ["geyserite-health"]
ENTRYPOINT ["geyserite"]
