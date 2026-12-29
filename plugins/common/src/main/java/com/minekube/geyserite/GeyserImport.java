package com.minekube.geyserite;

import java.io.IOException;
import java.nio.file.DirectoryStream;
import java.nio.file.FileVisitOption;
import java.nio.file.FileVisitResult;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.SimpleFileVisitor;
import java.nio.file.StandardCopyOption;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.ArrayList;
import java.util.EnumSet;
import java.util.List;

/** Takes over what the plugin of Geyser has left on this server, once. Its own files stay as they are. */
final class GeyserImport {
    private static final String CONFIG = "config.yml";
    /** The key that players trust and saved logins are in there, so nobody has to do anything again. */
    private static final List<String> FILES = List.of(
            "custom_mappings", "packs", "nethernet", "custom-skulls.yml", "key.pem", "permissions.yml",
            "saved-auth-chains.json");

    private GeyserImport() {}

    static void run(Host host) throws IOException {
        Path from = host.geyserFolder();
        Path to = host.folder();
        if (Files.exists(to.resolve(CONFIG)) || !Files.exists(from.resolve(CONFIG))) {
            return;
        }
        Files.createDirectories(to);
        List<String> taken = new ArrayList<>();
        for (String name : FILES) {
            if (Files.exists(from.resolve(name))) {
                copyAll(host, from.resolve(name), to.resolve(name));
                taken.add(name);
            }
        }
        Path options = to.resolve(Options.FILE);
        if (Yaml.read(from.resolve(CONFIG)).isOn("bedrock.clone-remote-port") && !Files.exists(options)) {
            // Geyserite removes it from the config, as only a plugin knows the port of the server
            Files.writeString(options, "# Bedrock players join on the port of the Java server\n"
                    + Options.CLONE_REMOTE_PORT + "=true\n");
        }
        // The last one, so that it starts over if something goes wrong
        copy(from.resolve(CONFIG), to.resolve(CONFIG));
        taken.add(CONFIG);
        host.log(Host.Level.INFO, "Took over from Geyser: " + String.join(", ", taken) + ", from " + from);

        List<String> extensions = extensions(from.resolve("extensions"));
        if (!extensions.isEmpty()) {
            host.log(Host.Level.WARN, "Extensions for Geyser need Java and don't run in Geyserite: "
                    + String.join(", ", extensions));
        }
    }

    private static List<String> extensions(Path folder) throws IOException {
        List<String> names = new ArrayList<>();
        if (Files.isDirectory(folder)) {
            try (DirectoryStream<Path> files = Files.newDirectoryStream(folder, "*.jar")) {
                files.forEach(file -> names.add(file.getFileName().toString()));
            }
        }
        return names;
    }

    /** Copies what isn't there yet. What nobody can read, such as a link to nowhere, is no reason not to start. */
    private static void copyAll(Host host, Path from, Path to) throws IOException {
        var links = EnumSet.of(FileVisitOption.FOLLOW_LINKS);
        Files.walkFileTree(from, links, Integer.MAX_VALUE, new SimpleFileVisitor<>() {
            @Override
            public FileVisitResult preVisitDirectory(Path folder, BasicFileAttributes attributes) throws IOException {
                Files.createDirectories(target(folder));
                return FileVisitResult.CONTINUE;
            }

            @Override
            public FileVisitResult visitFile(Path file, BasicFileAttributes attributes) throws IOException {
                if (!Files.isReadable(file)) {
                    return leaveOut(file);
                }
                if (!Files.exists(target(file))) {
                    copy(file, target(file));
                }
                return FileVisitResult.CONTINUE;
            }

            @Override
            public FileVisitResult visitFileFailed(Path file, IOException reason) {
                return leaveOut(file);
            }

            private FileVisitResult leaveOut(Path file) {
                host.log(Host.Level.WARN, "Cannot read " + file + ", so Geyserite does not take it over");
                return FileVisitResult.CONTINUE;
            }

            private Path target(Path file) {
                return file.equals(from) ? to : to.resolve(from.relativize(file).toString());
            }
        });
    }

    /** All of the file or nothing, also if the server is killed. With the permissions, as some of them are secret. */
    private static void copy(Path from, Path to) throws IOException {
        Path part = to.resolveSibling(to.getFileName() + ".part");
        Files.copy(from, part, StandardCopyOption.COPY_ATTRIBUTES, StandardCopyOption.REPLACE_EXISTING);
        Files.move(part, to, StandardCopyOption.REPLACE_EXISTING);
    }
}
