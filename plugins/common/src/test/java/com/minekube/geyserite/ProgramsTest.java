package com.minekube.geyserite;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.net.httpserver.HttpServer;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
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

    @TempDir
    Path plugins;

    private TestHost host;
    private Path bin;
    private HttpServer server;
    private byte[] served = PROGRAM;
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
            downloads.incrementAndGet();
            exchange.sendResponseHeaders(200, served.length);
            exchange.getResponseBody().write(served);
            exchange.close();
        });
        server.start();
    }

    @AfterEach
    void stop() {
        server.stop(0);
    }

    private Programs programs(String target) {
        return new Programs(host, pins, target, "http://127.0.0.1:" + server.getAddress().getPort() + "/v");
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
        assertTrue(problem.getMessage().contains("larger"), problem.getMessage());
        assertEquals(List.of(), files());
    }

    @Test
    void replacesAFileThatIsBroken() throws Exception {
        Files.write(bin.resolve("geyserite-1.2.3-linux-amd64"), new byte[PROGRAM.length]);
        assertArrayEquals(PROGRAM, Files.readAllBytes(programs("linux-amd64").find()));
    }

    @Test
    void takesTheFileThatSomebodyPutThere() throws Exception {
        server.stop(0);
        Problem problem = assertThrows(Problem.class, () -> programs("linux-amd64").find());
        assertTrue(problem.getMessage().contains("Download http"), problem.getMessage());
        Files.write(bin.resolve("geyserite-linux-amd64"), PROGRAM);
        assertTrue(Files.isExecutable(programs("linux-amd64").find()));
        assertEquals(List.of("geyserite-1.2.3-linux-amd64"), files());
    }

    @Test
    void removesOnlyItsOwnOldFiles() throws Exception {
        for (String name : List.of(
                "geyserite-1.2.2-linux-amd64", "geyserite-0.9.0-linux-amd64-musl", "geyserite-1.0.0-rc.1-windows-amd64.exe",
                "download123.part", "geyserite-mine", "notes.txt")) {
            Files.writeString(bin.resolve(name), "");
        }
        programs("linux-amd64").find();
        assertEquals(List.of("geyserite-1.2.3-linux-amd64", "geyserite-mine", "notes.txt"), files());
    }

    @Test
    void saysIfThereIsNone() {
        Problem problem = assertThrows(Problem.class, () -> programs("linux-arm64").find());
        assertTrue(problem.getMessage().contains("no released program for linux-arm64"), problem.getMessage());
    }
}
