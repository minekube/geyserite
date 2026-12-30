package com.minekube.geyserite;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.net.httpserver.HttpServer;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.attribute.FileTime;
import java.security.MessageDigest;
import java.time.Duration;
import java.time.Instant;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import java.util.Properties;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.stream.Stream;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class ProgramsTest {
    private static final byte[] PROGRAM = "a program".repeat(20_000).getBytes();

    private static final Timing FAST = new Timing(
            Duration.ofSeconds(10), Duration.ofMillis(20), Duration.ofMillis(50), Duration.ofMinutes(1), 3, 4);

    @TempDir
    Path plugins;

    private TestHost host;
    private Path bin;
    private HttpServer server;
    private volatile byte[] served = PROGRAM;
    private int failures;
    private final AtomicInteger downloads = new AtomicInteger();
    private final Properties pins = new Properties();

    @BeforeEach
    void start() throws Exception {
        host = new TestHost(plugins);
        bin = Files.createDirectories(host.folder().resolve("bin"));
        pins.setProperty("version", "1.2.3");
        pins.setProperty("linux-amd64.size", String.valueOf(PROGRAM.length));
        pins.setProperty(
                "linux-amd64.sha256", HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(PROGRAM)));
        server = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 0);
        // GitHub sends everybody to another address, too
        server.createContext("/v1.2.3/geyserite-linux-amd64", exchange -> {
            exchange.getResponseHeaders().add("Location", "/files/1");
            exchange.sendResponseHeaders(302, -1);
            exchange.close();
        });
        server.createContext("/files/1", exchange -> {
            if (downloads.incrementAndGet() <= failures) {
                exchange.sendResponseHeaders(503, -1);
            } else {
                exchange.sendResponseHeaders(200, served.length);
                exchange.getResponseBody().write(served);
            }
            exchange.close();
        });
        server.start();
    }

    @AfterEach
    void stop() {
        server.stop(0);
    }

    private Programs programs(String target) {
        return new Programs(host, FAST, pins, target, "http://127.0.0.1:" + server.getAddress().getPort() + "/v");
    }

    private List<String> files() throws Exception {
        try (Stream<Path> files = Files.list(bin)) {
            return files.map(file -> file.getFileName().toString()).sorted().toList();
        }
    }

    @Test
    void downloadsOnce() throws Exception {
        Path program = programs("linux-amd64").find();
        assertEquals(bin.resolve("geyserite-1.2.3-linux-amd64"), program);
        assertArrayEquals(PROGRAM, Files.readAllBytes(program));
        assertTrue(Files.isExecutable(program));
        assertEquals(program, programs("linux-amd64").find());
        assertEquals(1, downloads.get());
    }

    @Test
    void neverKeepsAnotherFile() throws Exception {
        served = PROGRAM.clone();
        served[5]++;
        Problem problem = assertThrows(Problem.class, () -> programs("linux-amd64").find());
        assertTrue(problem.getMessage().contains("another checksum"), problem.getMessage());
        assertTrue(problem.getMessage().contains(bin.toString()), problem.getMessage());
        served = new byte[PROGRAM.length + 1];
        problem = assertThrows(Problem.class, () -> programs("linux-amd64").find());
        assertTrue(problem.getMessage().contains("another checksum"), problem.getMessage());
        assertEquals(List.of(), files());
        assertEquals(2, downloads.get(), "it would be the same file again");
    }

    @Test
    void waitsForTheNetwork() throws Exception {
        failures = 5;
        assertArrayEquals(PROGRAM, Files.readAllBytes(programs("linux-amd64").find()));
        assertEquals(6, downloads.get());
        assertEquals(1, host.count("WARN Cannot download the program yet"), "once is enough");
        assertEquals(1, host.count("status 503"));
    }

    @Test
    void triesAgainIfTheDownloadIsCutOff() throws Exception {
        served = Arrays.copyOf(PROGRAM, 1000);
        Thread owner = new Thread(() -> {
            host.await("it ended after 1000 of " + PROGRAM.length + " bytes");
            served = PROGRAM;
        });
        owner.start();
        assertArrayEquals(PROGRAM, Files.readAllBytes(programs("linux-amd64").find()));
        owner.join();
    }

    @Test
    void stopsWaitingWithTheServer() throws Exception {
        failures = Integer.MAX_VALUE;
        Thread waiting = new Thread(() -> assertThrows(Exception.class, () -> programs("linux-amd64").find()));
        waiting.start();
        host.await("Cannot download the program yet");
        waiting.interrupt();
        waiting.join(5000);
        assertFalse(waiting.isAlive());
    }

    @Test
    void replacesAFileThatIsBroken() throws Exception {
        Files.write(bin.resolve("geyserite-1.2.3-linux-amd64"), new byte[PROGRAM.length]);
        assertArrayEquals(PROGRAM, Files.readAllBytes(programs("linux-amd64").find()));
    }

    @Test
    void takesTheFileThatSomebodyPutThere() throws Exception {
        server.stop(0);
        Path given = bin.resolve("geyserite-linux-amd64");
        Files.write(given, Arrays.copyOf(PROGRAM, 1000));
        Thread owner = new Thread(() -> {
            host.await("WARN " + given + " is not the program of version 1.2.3");
            host.await("You can also download http");
            try {
                Path whole = Files.write(plugins.resolve("whole"), PROGRAM);
                Files.move(whole, given, StandardCopyOption.REPLACE_EXISTING);
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
        });
        owner.start();
        // Without another start
        assertTrue(Files.isExecutable(programs("linux-amd64").find()));
        owner.join();
        assertEquals(List.of("geyserite-1.2.3-linux-amd64"), files());
    }

    @Test
    void removesOnlyItsOwnOldFiles() throws Exception {
        for (String name : List.of(
                "geyserite-1.2.2-linux-amd64", "geyserite-0.9.0-linux-amd64-musl", "geyserite-1.0.0-rc.1-windows-amd64.exe",
                "download123.part", "geyserite-mine", "notes.txt")) {
            Files.writeString(bin.resolve(name), "");
        }
        Files.setLastModifiedTime(bin.resolve("download123.part"), FileTime.from(Instant.now().minus(Duration.ofDays(2))));
        Files.writeString(bin.resolve("download456.part"), "of another server with the same folder");
        programs("linux-amd64").find();
        assertEquals(List.of("download456.part", "geyserite-1.2.3-linux-amd64", "geyserite-mine", "notes.txt"), files());
    }

    @Test
    void saysIfThereIsNone() {
        Problem problem = assertThrows(Problem.class, () -> programs("linux-arm64").find());
        assertTrue(problem.getMessage().contains("no released program for linux-arm64"), problem.getMessage());
    }
}
