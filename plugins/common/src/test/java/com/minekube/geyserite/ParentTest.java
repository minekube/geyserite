package com.minekube.geyserite;

import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.BufferedReader;
import java.net.DatagramSocket;
import java.nio.file.Path;
import java.util.List;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.EnabledIfEnvironmentVariable;
import org.junit.jupiter.api.io.TempDir;

/** A server that is killed, so that nothing of the plugin can run anymore. */
class ParentTest {
    @TempDir
    Path plugins;

    @AfterEach
    void clean() throws Exception {
        TestHost.clean(plugins);
    }

    /** The server. It says which process it has started. */
    public static final class Server {
        private Server() {}

        public static void main(String[] arguments) throws Exception {
            TestHost host = new TestHost(Path.of(arguments[0]));
            String program = arguments[1];
            Geyserite geyserite = new Geyserite(
                    host, Timing.USUAL, () -> program.equals("fake") ? FakeGeyserite.command("usual") : List.of(program));
            geyserite.start(new JavaServer("", 25565, false));
            host.await("Bedrock players can join");
            geyserite.command(new String[] {"list"}, false, line -> {});
            host.await("Online Players");
            geyserite.command(new String[0], false, System.out::println);
            Thread.sleep(60_000);
        }
    }

    @Test
    void takesTheProgramWithIt() throws Exception {
        check("fake", 0);
    }

    /** With the real one. It needs no server for this. */
    @Test
    @EnabledIfEnvironmentVariable(named = "GEYSERITE_BIN", matches = ".+")
    void takesTheRealProgramWithIt() throws Exception {
        int port;
        try (DatagramSocket socket = new DatagramSocket()) {
            port = socket.getLocalPort();
        }
        check(System.getenv("GEYSERITE_BIN"), port);
        // Nobody has it anymore
        new DatagramSocket(port).close();
    }

    private void check(String program, int port) throws Exception {
        ProcessBuilder builder = new ProcessBuilder(
                FakeGeyserite.java(), "-cp", System.getProperty("java.class.path"), Server.class.getName(),
                plugins.toString(), program);
        builder.environment().put("GEYSER_BEDROCK_PORT", String.valueOf(port));
        // Nobody outside has to know about the tests
        builder.environment().put("GEYSER_STUN_SERVERS", "");
        Process server = builder.redirectError(ProcessBuilder.Redirect.INHERIT).start();
        try (BufferedReader output = server.inputReader()) {
            String status = String.valueOf(output.readLine());
            assertTrue(status.contains(" as process "), status);
            long id = Long.parseLong(status.replaceAll(".* as process (\\d+).*", "$1"));
            ProcessHandle child = ProcessHandle.of(id).orElseThrow();
            server.destroyForcibly().waitFor();
            child.onExit().get(20, TimeUnit.SECONDS);
        } finally {
            server.destroyForcibly();
        }
    }
}
