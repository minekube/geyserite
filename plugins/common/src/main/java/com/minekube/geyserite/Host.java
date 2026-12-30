package com.minekube.geyserite;

import java.nio.file.Path;

/** What Geyserite needs from the server that it is installed on. */
public interface Host {
    enum Level {
        INFO,
        WARN,
        ERROR
    }

    /**
     * Where the config, the program and everything else of Geyserite is. It is absolute like all folders here, because the
     * program starts in another one than the server.
     */
    Path folder();

    /** Where the plugin of Geyser has its config on such a server, whether it is there or not. */
    Path geyserFolder();

    boolean hasGeyser();

    /** The folder of Floodgate, or null without it. */
    Path floodgateFolder();

    /** From any thread. */
    void log(Level level, String line);
}
