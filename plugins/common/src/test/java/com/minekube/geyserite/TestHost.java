package com.minekube.geyserite;

import static org.junit.jupiter.api.Assertions.fail;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.function.BooleanSupplier;

/** A server with nothing but folders and a log. */
final class TestHost implements Host {
    private final Path plugins;
    final List<String> log = new CopyOnWriteArrayList<>();
    boolean hasGeyser;
    boolean hasFloodgate;

    TestHost(Path plugins) throws IOException {
        this.plugins = plugins;
        Files.createDirectories(folder());
    }

    @Override
    public Path folder() {
        return plugins.resolve("Geyserite");
    }

    @Override
    public Path geyserFolder() {
        return plugins.resolve("Geyser-Spigot");
    }

    @Override
    public boolean hasGeyser() {
        return hasGeyser;
    }

    @Override
    public Path floodgateFolder() {
        return hasFloodgate ? plugins.resolve("floodgate") : null;
    }

    @Override
    public void log(Level level, String line) {
        log.add(level + " " + line);
    }

    long count(String part) {
        return log.stream().filter(line -> line.contains(part)).count();
    }

    void await(String part) {
        await(part, () -> count(part) > 0);
    }

    void await(String what, BooleanSupplier condition) {
        long deadline = System.nanoTime() + Duration.ofSeconds(30).toNanos();
        while (!condition.getAsBoolean()) {
            if (System.nanoTime() > deadline) {
                fail("Not there: " + what + "\n" + String.join("\n", log));
            }
            try {
                Thread.sleep(10);
            } catch (InterruptedException e) {
                throw new IllegalStateException(e);
            }
        }
    }
}
