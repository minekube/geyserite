package com.minekube.geyserite;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Path;
import org.junit.jupiter.api.Test;

class YamlTest {
    @Test
    void findsOptions() {
        Yaml yaml = new Yaml("""
                # A comment: with a colon
                bedrock:
                    address: 0.0.0.0
                    port: 19132   # the usual one

                    # Something about the port
                    clone-remote-port: True
                    signaling:
                        mode: "builtin"
                java: # the server
                  auth-type: 'online'
                  motd: "a # b: c"
                list:
                  - name: x
                "quoted": 1
                empty:
                last: http://example.com
                """.lines().toList());
        assertEquals("19132", yaml.get("bedrock.port", ""));
        assertTrue(yaml.isOn("bedrock.clone-remote-port"));
        assertEquals("builtin", yaml.get("bedrock.signaling.mode", ""));
        assertEquals("online", yaml.get("java.auth-type", ""));
        assertEquals("a # b: c", yaml.get("java.motd", ""));
        assertEquals("1", yaml.get("quoted", ""));
        assertEquals("none", yaml.get("empty", "none"));
        assertEquals("http://example.com", yaml.get("last", ""));
        assertFalse(yaml.isOn("bedrock.port"));
    }

    @Test
    void needsNoFile() {
        assertEquals("x", Yaml.read(Path.of("not", "there")).get("a", "x"));
    }
}
