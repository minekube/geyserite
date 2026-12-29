package com.minekube.geyserite;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;

/** Behaves like the program as far as the plugin can see. The first argument is how. */
public final class FakeGeyserite {
    private FakeGeyserite() {}

    public static void main(String[] arguments) throws Exception {
        Files.writeString(Path.of("arguments"), String.join("\n", arguments));
        say("INFO", "Loading Geyserite");
        switch (arguments[0]) {
            case "broken" -> {
                say("ERROR", "Address already in use");
                System.out.println("and a second line about it");
                System.exit(1);
            }
            case "other-version" -> System.exit(2);
            default -> {}
        }
        Files.createDirectories(Path.of("cache"));
        Files.writeString(Path.of("cache", "health"), "");
        // In another language, as the config may say
        say("INFO", "Klar (0.1s)!");
        var input = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
        String line;
        while ((line = input.readLine()) != null) {
            switch (line) {
                case "geyser crash" -> System.exit(3);
                case "geyser quit" -> System.exit(0);
                case "geyser list" -> say("INFO", "Online Players (1): Jürgen");
                default -> say("WARN", "Unknown: " + line);
            }
        }
        if (arguments[0].equals("stubborn")) {
            Thread.sleep(60_000);
        }
        say("INFO", "Shutting down");
        Files.writeString(Path.of("stopped"), "");
    }

    private static void say(String level, String text) throws IOException {
        System.out.write(("[12:34:56 " + level + "] " + text + "\n").getBytes(StandardCharsets.UTF_8));
        System.out.flush();
    }

    /** How to start it. */
    static List<String> command(String how) {
        return List.of(
                java(), "-XX:TieredStopAtLevel=1", "-XX:+UseSerialGC", "-Xmx32m", "-cp",
                System.getProperty("java.class.path"), FakeGeyserite.class.getName(), how);
    }

    static String java() {
        return ProcessHandle.current().info().command().orElseThrow();
    }
}
