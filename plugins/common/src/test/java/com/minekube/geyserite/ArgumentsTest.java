package com.minekube.geyserite;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class ArgumentsTest {
    @TempDir
    Path plugins;

    private TestHost host;
    private JavaServer server = new JavaServer("0.0.0.0", 25565, false);
    private String config = "";
    private boolean clones;
    private final Properties system = new Properties();
    private final Map<String, String> variables = new HashMap<>();

    @BeforeEach
    void prepare() throws Exception {
        host = new TestHost(plugins);
    }

    private Arguments arguments() throws Problem {
        return Arguments.of(
                host, server, new Yaml(config.lines().toList()), new Options(null, clones), system, variables);
    }

    private void has(String argument) throws Problem {
        assertTrue(arguments().list().contains(argument), arguments().list().toString());
    }

    private void hasNo(String part) throws Problem {
        assertFalse(arguments().list().stream().anyMatch(it -> it.contains(part)), arguments().list().toString());
    }

    @Test
    void needsNoConfig() throws Problem {
        assertEquals(
                List.of("--stop-with-input", "--java.address=127.0.0.1", "--java.port=25565", "--java.forward-hostname=true"),
                arguments().list());
        assertEquals("19132", arguments().port());
        assertEquals(List.of(), arguments().warnings());
    }

    @Test
    void asksTheServerWhereItListens() throws Problem {
        for (String everywhere : new String[] {null, "", "0.0.0.0", "::", "0:0:0:0:0:0:0:0"}) {
            assertEquals("127.0.0.1", new JavaServer(everywhere, 1, false).address());
        }
        server = new JavaServer("10.1.2.3", 25566, true);
        has("--java.address=10.1.2.3");
        has("--java.port=25566");
        has("--advanced.java.use-haproxy-protocol=true");
        server = new JavaServer("unix:/run/server", -1, false);
        assertThrows(Problem.class, this::arguments);
    }

    @Test
    void usesFloodgate() throws Exception {
        host.hasFloodgate = true;
        assertTrue(assertThrows(Problem.class, this::arguments).getMessage().contains("key.pem"));
        Path key = Files.writeString(Files.createDirectories(plugins.resolve("floodgate")).resolve("key.pem"), "");
        has("--java.auth-type=floodgate");
        has("--advanced.floodgate-key-file=" + key.toAbsolutePath());
    }

    @Test
    void needsFloodgateIfTheConfigSaysSo() {
        for (String section : List.of("java", "remote")) {
            config = section + ":\n  auth-type: floodgate";
            assertTrue(assertThrows(Problem.class, this::arguments).getMessage().contains("Floodgate is not installed"));
        }
        config = "";
        variables.put("GEYSER_JAVA_AUTH_TYPE", "floodgate");
        assertThrows(Problem.class, this::arguments);
    }

    @Test
    void takesThePortOfTheHost() throws Problem {
        config = "bedrock:\n  port: 1000";
        assertEquals("1000", arguments().port());
        hasNo("bedrock.port");
        variables.put("GEYSER_BEDROCK_PORT", "tcp://10.0.0.1:19132");
        assertEquals("1000", arguments().port());
        variables.put("GEYSER_BEDROCK_PORT", "1001");
        assertEquals("1001", arguments().port());
        system.setProperty("pluginUdpPort", "1002");
        has("--bedrock.port=1002");
        // The host opens no other port
        has("--bedrock.webrtc-port=0");
        config = "bedrock:\n  transport: both";
        hasNo("webrtc-port");
        system.setProperty("geyserUdpPort", "1003");
        system.setProperty("geyserUdpAddress", "10.1.2.3");
        has("--bedrock.port=1003");
        has("--bedrock.address=10.1.2.3");
        hasNo("geyserUdp");
        system.setProperty("geyserUdpPort", "-1");
        assertTrue(assertThrows(Problem.class, this::arguments).getMessage().contains("turned off UDP"));
    }

    @Test
    void canShareThePortOfTheServer() throws Problem {
        server = new JavaServer("10.1.2.3", 25565, false);
        system.setProperty("geyserUdpPort", "server");
        system.setProperty("geyserUdpAddress", "server");
        has("--bedrock.port=25565");
        has("--bedrock.address=10.1.2.3");
        // The server already has the port for TCP
        has("--bedrock.signaling.mode=nxs");
        assertEquals(1, arguments().warnings().size());
        system.setProperty("geyserSignalingPort", "19132");
        hasNo("signaling.mode");
        has("-DgeyserSignalingPort=19132");

        system.clear();
        clones = true;
        has("--bedrock.port=25565");
        clones = false;
        config = "bedrock:\n  clone-remote-port: true";
        has("--bedrock.port=25565");
    }
}
