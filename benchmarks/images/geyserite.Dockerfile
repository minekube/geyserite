# A binary that was built elsewhere, in the same image as the Dockerfile of the repository
FROM gcr.io/distroless/cc-debian12:nonroot
COPY --chmod=755 geyserite /usr/local/bin/geyserite
COPY --chown=65532:65532 data /data
WORKDIR /data
VOLUME /data
HEALTHCHECK --interval=30s --timeout=5s --start-period=30s CMD ["geyserite", "--health"]
ENTRYPOINT ["geyserite"]
