package com.minekube.geyserite;

import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Locale;
import java.util.stream.Stream;

/** Which of the released programs runs on this machine. */
final class Machine {
    /** What the programs for a Linux with glibc are built with. The ones for musl need no library at all. */
    static final String GLIBC = "GLIBC_2.36";

    private Machine() {}

    /** The end of the name that the program has in a release, such as {@code linux-amd64-musl}. */
    static String target() throws Problem {
        return target(System.getProperty("os.name"), System.getProperty("os.arch"), Path.of("/proc/self/maps"));
    }

    static String target(String system, String processor, Path maps) throws Problem {
        String os = system.toLowerCase(Locale.ROOT);
        String arch = switch (processor.toLowerCase(Locale.ROOT)) {
            case "amd64", "x86_64" -> "amd64";
            case "aarch64", "arm64" -> "arm64";
            default -> "";
        };
        if (os.startsWith("linux") && !arch.isEmpty()) {
            return "linux-" + arch + (hasGlibc(maps) ? "" : "-musl");
        }
        if (os.startsWith("windows") && arch.equals("amd64")) {
            return "windows-amd64";
        }
        if (os.startsWith("mac") && arch.equals("arm64")) {
            return "darwin-arm64";
        }
        throw new Problem("There is no Geyserite for " + system + " on " + processor + ". It runs on Linux with amd64 or"
                + " arm64, Windows with amd64, and macOS with arm64. A Java with 32 bits looks like the wrong machine,"
                + " too: use one with 64 bits then.");
    }

    /** Looks into the C library that Java itself uses, as others can be installed next to it. */
    private static boolean hasGlibc(Path maps) {
        try (Stream<String> lines = Files.lines(maps, StandardCharsets.ISO_8859_1)) {
            String library = lines.map(line -> line.substring(line.indexOf('/') + 1))
                    .filter(file -> file.endsWith("/libc.so.6") || file.matches(".*/libc-2\\.\\d+\\.so"))
                    .findFirst()
                    .orElse(null);
            return library != null && contains(Path.of("/" + library), GLIBC + "\0");
        } catch (IOException | RuntimeException e) {
            return false;
        }
    }

    private static boolean contains(Path file, String text) throws IOException {
        byte[] wanted = text.getBytes(StandardCharsets.ISO_8859_1);
        byte[] buffer = new byte[1 << 16];
        try (InputStream input = Files.newInputStream(file)) {
            int kept = 0;
            int read;
            while ((read = input.read(buffer, kept, buffer.length - kept)) >= 0) {
                int length = kept + read;
                if (new String(buffer, 0, length, StandardCharsets.ISO_8859_1).contains(text)) {
                    return true;
                }
                // It can be in two parts
                kept = Math.min(length, wanted.length - 1);
                System.arraycopy(buffer, length - kept, buffer, 0, kept);
            }
        }
        return false;
    }
}
