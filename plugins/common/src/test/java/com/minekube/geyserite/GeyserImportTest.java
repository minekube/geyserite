package com.minekube.geyserite;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.stream.Stream;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.DisabledOnOs;
import org.junit.jupiter.api.condition.OS;
import org.junit.jupiter.api.io.TempDir;

class GeyserImportTest {
    @TempDir
    Path plugins;

    private TestHost host;

    @BeforeEach
    void prepare() throws Exception {
        host = new TestHost(plugins);
        write("config.yml", "bedrock:\n  clone-remote-port: true\n");
        write("packs/a.mcpack", "pack");
        write("custom_mappings/deep/b.json", "{}");
        write("extensions/Some.jar", "");
        write("cache/big", "");
    }

    private void write(String name, String content) throws Exception {
        Path file = host.geyserFolder().resolve(name);
        Files.createDirectories(file.getParent());
        Files.writeString(file, content);
    }

    @Test
    void takesOverWhatGeyserHas() throws Exception {
        GeyserImport.run(host);
        Path folder = host.folder();
        assertEquals("pack", Files.readString(folder.resolve("packs/a.mcpack")));
        assertEquals("{}", Files.readString(folder.resolve("custom_mappings/deep/b.json")));
        assertTrue(Files.readString(folder.resolve("config.yml")).contains("clone-remote-port"));
        assertTrue(Options.read(folder).cloneRemotePort());
        assertFalse(Files.exists(folder.resolve("cache")));
        assertFalse(Files.exists(folder.resolve("extensions")));
        assertEquals(1, host.count("INFO Took over from Geyser: custom_mappings, packs, config.yml, from "));
        assertEquals(1, host.count("WARN Extensions for Geyser need Java and don't run in Geyserite: Some.jar"));
        assertTrue(Files.exists(host.geyserFolder().resolve("packs/a.mcpack")), "it is a copy");
    }

    @Test
    void keepsWhatIsThereAlready() throws Exception {
        Files.createDirectories(host.folder().resolve("packs"));
        Files.writeString(host.folder().resolve("packs/a.mcpack"), "newer");
        write("packs/b.mcpack", "other");
        GeyserImport.run(host);
        assertEquals("newer", Files.readString(host.folder().resolve("packs/a.mcpack")));
        assertEquals("other", Files.readString(host.folder().resolve("packs/b.mcpack")));
    }

    @Test
    @DisabledOnOs(OS.WINDOWS) // Links need a permission there
    void leavesOutWhatItCannotRead() throws Exception {
        Path link = host.geyserFolder().resolve("packs/gone.mcpack");
        Files.createSymbolicLink(link, Path.of("nowhere"));
        GeyserImport.run(host);
        assertEquals("pack", Files.readString(host.folder().resolve("packs/a.mcpack")));
        assertTrue(Files.exists(host.folder().resolve("config.yml")));
        assertEquals(1, host.count("WARN Cannot read " + link));
        try (Stream<Path> packs = Files.list(host.folder().resolve("packs"))) {
            assertEquals(1, packs.count(), "nothing half is left");
        }
    }

    @Test
    void neverTouchesAConfigThatIsThere() throws Exception {
        Files.writeString(host.folder().resolve("config.yml"), "mine");
        GeyserImport.run(host);
        assertEquals("mine", Files.readString(host.folder().resolve("config.yml")));
        assertFalse(Files.exists(host.folder().resolve("packs")));
    }

    @Test
    void readsItsOwnOptions() throws Exception {
        Path folder = host.folder();
        assertEquals(new Options(null, false), Options.read(folder));
        Files.writeString(folder.resolve(Options.FILE), "program=../geyserite\n");
        assertEquals(folder.resolve("../geyserite").toAbsolutePath(), Options.read(folder).program());
    }
}
