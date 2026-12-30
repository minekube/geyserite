package com.minekube.geyserite;

import java.io.IOException;
import java.io.Reader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Properties;

/**
 * The few options that belong to the plugin and not to Geyserite, so {@code config.yml} can't have them. The file is
 * only there if somebody needs it.
 *
 * @param program another program than the one of this version, or null
 * @param cloneRemotePort whether Bedrock players join on the port of the Java server
 */
record Options(Path program, boolean cloneRemotePort) {
    static final String FILE = "plugin.properties";
    static final String CLONE_REMOTE_PORT = "clone-remote-port";

    static Options read(Path folder) throws Problem {
        Path file = folder.resolve(FILE);
        Properties properties = new Properties();
        if (Files.exists(file)) {
            try (Reader reader = Files.newBufferedReader(file)) {
                properties.load(reader);
            } catch (IOException | IllegalArgumentException e) {
                // The latter is for a backslash with something behind it that is none of its meanings
                throw new Problem("Cannot read " + file + ": " + e.getMessage());
            }
        }
        String program = properties.getProperty("program", "").strip();
        boolean clone = Boolean.parseBoolean(properties.getProperty(CLONE_REMOTE_PORT, "").strip());
        return new Options(program.isEmpty() ? null : folder.resolve(program).toAbsolutePath(), clone);
    }
}
