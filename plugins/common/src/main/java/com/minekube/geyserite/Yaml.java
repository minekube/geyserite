package com.minekube.geyserite;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayDeque;
import java.util.Deque;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * Single options of a config, such as {@code java.auth-type}. The program reads the config itself, so this only has to
 * understand what a few options look like, and needs no library.
 */
public final class Yaml {
    private record Section(int indent, String path) {}

    private final Map<String, String> options = new HashMap<>();

    Yaml(List<String> lines) {
        Deque<Section> sections = new ArrayDeque<>();
        sections.push(new Section(-1, ""));
        for (String line : lines) {
            String text = line.strip();
            int colon = text.endsWith(":") ? text.length() - 1 : text.indexOf(": ");
            if (colon <= 0 || text.startsWith("#") || text.startsWith("- ")) {
                continue;
            }
            int indent = line.indexOf(text);
            while (sections.element().indent >= indent) {
                sections.pop();
            }
            String path = sections.element().path + unquoted(text.substring(0, colon).strip());
            String value = colon + 1 < text.length() ? value(text.substring(colon + 1).strip()) : "";
            if (value.isEmpty()) {
                sections.push(new Section(indent, path + "."));
            } else {
                options.put(path, value);
            }
        }
    }

    /** Without the file, or if nobody may read it, there are no options. */
    public static Yaml read(Path file) {
        try {
            return new Yaml(Files.readAllLines(file, StandardCharsets.UTF_8));
        } catch (IOException e) {
            return new Yaml(List.of());
        }
    }

    public String get(String path, String otherwise) {
        return options.getOrDefault(path, otherwise);
    }

    public boolean isOn(String path) {
        return "true".equalsIgnoreCase(options.get(path));
    }

    private static String value(String text) {
        if (text.startsWith("\"") || text.startsWith("'")) {
            int end = text.indexOf(text.charAt(0), 1);
            return end < 0 ? text : text.substring(1, end);
        }
        int comment = text.startsWith("#") ? 0 : text.indexOf(" #");
        return comment < 0 ? text : text.substring(0, comment).strip();
    }

    private static String unquoted(String key) {
        boolean quoted = key.length() > 1 && (key.startsWith("\"") || key.startsWith("'"));
        return quoted ? key.substring(1, key.length() - 1) : key;
    }
}
