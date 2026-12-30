package com.minekube.geyserite;

import java.util.List;
import java.util.function.Consumer;

/**
 * Runs Geyserite as a program of its own next to the server. Nothing here waits for a download or for the program,
 * except for {@link #stop()}, and whatever goes wrong only ends in the log: the server never stops because of it.
 */
public final class Geyserite {
    /** Who may use the command of the same name. */
    public static final String PERMISSION = "geyserite.command";

    private final Host host;
    private final Timing timing;
    private final Launcher launcher;
    private JavaServer server;
    /** The last one, even if it has ended. */
    private volatile Run run;
    /** Why it can't run on this server at all, or null. */
    private volatile String refusal;

    /** How to start a program. The tests have one of their own. */
    interface Launcher {
        List<String> command() throws Exception;
    }

    public Geyserite(Host host) {
        this(host, Timing.USUAL, () -> {
            Options options = Options.read(host.folder());
            return List.of((options.program() != null ? options.program() : new Programs(host, Timing.USUAL).find()).toString());
        });
    }

    Geyserite(Host host, Timing timing, Launcher launcher) {
        this.host = host;
        this.timing = timing;
        this.launcher = launcher;
    }

    /** Call it when Java players can join. It returns at once. */
    public synchronized void start(JavaServer server) {
        stop();
        refusal = null;
        this.server = server;
        run = new Run(host, timing, launcher, server);
        run.start();
    }

    /** Call it instead of {@link #start} if Geyserite doesn't belong on this server. The reason is for its owner. */
    public void refuse(String reason) {
        refusal = reason;
        host.log(Host.Level.ERROR, reason);
    }

    String refusal() {
        return refusal;
    }

    /** Returns when the players have been sent away and nobody uses the port anymore. */
    public synchronized void stop() {
        if (run != null) {
            run.end();
        }
    }

    /**
     * Whether this did something, which it doesn't before the server has started for the first time. It can wait for the
     * old one, so not on a thread that others need.
     */
    synchronized boolean restart() {
        if (server == null) {
            return false;
        }
        start(server);
        return true;
    }

    /**
     * Runs the command with these words behind its name. The answers come later, and from any thread.
     *
     * @param seesLog whether it was typed in the console, which shows what Geyserite says anyway
     */
    public void command(String[] words, boolean seesLog, Consumer<String> answer) {
        Commands.run(this, words, seesLog, answer);
    }

    /** What the last word could become. */
    public List<String> suggest(String[] words) {
        return Commands.suggest(words);
    }

    /** What there is to know about it, or null if it was never started. */
    Run run() {
        return run;
    }
}
