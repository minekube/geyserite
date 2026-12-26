# With the classes and profiles of an earlier run (JEP 483, 514 and 515), which makes the start faster
FROM geybench-java
COPY --chmod=644 geyser.aot /opt/geyser.aot
