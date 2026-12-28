# With the classes and profiles of an earlier run (JEP 483, 514 and 515), which makes the start faster
ARG FROM
FROM ${FROM}
COPY --chmod=644 geyser.aot /opt/geyser.aot
