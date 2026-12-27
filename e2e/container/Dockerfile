# The tools that look at the server from beside it, and the system the test program runs in: docker build -t geymem:tools e2e/container
FROM debian:bookworm-slim
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends iproute2 ca-certificates >/dev/null && rm -rf /var/lib/apt/lists/*
