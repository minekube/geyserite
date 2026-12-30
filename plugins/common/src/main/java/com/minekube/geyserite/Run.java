package com.minekube.geyserite;

import com.minekube.geyserite.Host.Level;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.OutputStream;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** The time from one start to the next stop, with a new process after each crash. One thread does all of it. */
final class Run extends Thread {
    enum State {
        PREPARING,
        STARTING,
        RUNNING,
        WAITING,
        STOPPED,
        FAILED
    }

    /** How long the lines that follow a command count as its answer. */
    private static final long ANSWER_TIME = TimeUnit.SECONDS.toNanos(2);
    private static final Pattern ERROR_NUMBER = Pattern.compile("error[=:] ?(\\d+)");

    private record Listener(Consumer<String> answer, long until) {}

    private final Host host;
    private final Timing timing;
    private final Geyserite.Launcher launcher;
    private final JavaServer server;

    private volatile State state = State.PREPARING;
    private volatile String port = "";
    private volatile long readySince;
    private volatile int restarts;
    private volatile Listener listener;
    /** Both change together, so that a stop never misses a process that is just starting. */
    private Process process;
    private boolean stopping;

    Run(Host host, Timing timing, Geyserite.Launcher launcher, JavaServer server) {
        super("Geyserite");
        setDaemon(true);
        this.host = host;
        this.timing = timing;
        this.launcher = launcher;
        this.server = server;
    }

    @Override
    public void run() {
        try {
            supervise();
            state = state == State.FAILED ? state : State.STOPPED;
        } catch (Problem e) {
            fail(e.getMessage());
        } catch (InterruptedException e) {
            state = State.STOPPED;
        } catch (Exception | LinkageError e) {
            if (isStopping()) {
                state = State.STOPPED;
            } else {
                fail("Something went wrong: " + e);
            }
        }
    }

    private void fail(String reason) {
        state = State.FAILED;
        host.log(Level.ERROR, reason);
        if (host.hasGeyser()) {
            // They can, with that one
            return;
        }
        host.log(Level.ERROR, "Bedrock players can't join now. Java players can. Use /geyserite restart to try it again.");
    }

    private void supervise() throws Exception {
        if (host.hasGeyser()) {
            throw new Problem("Geyser is installed as well, and only one of the two can let Bedrock players in. Remove the jar"
                    + " of Geyser to use Geyserite, which then takes over its config. Or remove Geyserite.");
        }
        GeyserImport.run(host);
        List<String> program = launcher.command();
        int failures = 0;
        while (true) {
            // The config can be another one after each start
            Arguments arguments = Arguments.of(
                    host, server, Yaml.read(host.folder().resolve("config.yml")), Options.read(host.folder()),
                    System.getProperties(), System.getenv());
            port = arguments.port();
            arguments.warnings().forEach(warning -> host.log(Level.WARN, warning));
            List<String> command = new ArrayList<>(program);
            command.addAll(arguments.list());

            state = State.STARTING;
            readySince = 0;
            int code = runOnce(command);
            if (isStopping()) {
                return;
            }
            boolean wasReady = readySince != 0;
            if (code == 0) {
                host.log(Level.INFO, "Geyserite was stopped. Use /geyserite start to start it again.");
                return;
            }
            if (code == 2) {
                throw new Problem("The program does not know the arguments of this plugin, so it belongs to another version.");
            }
            if (wasReady && System.nanoTime() - readySince > timing.stable().toNanos()) {
                failures = 0;
            }
            failures++;
            boolean hasEverRun = wasReady || restarts > 0;
            if (failures >= (hasEverRun ? timing.crashes() : timing.startAttempts())) {
                throw new Problem(hasEverRun
                        ? "Geyserite ended " + failures + " times in a row, the last time with " + code + "."
                        : "Geyserite does not start. The reason is above.");
            }
            Duration pause = timing.pauseAfter(failures);
            host.log(Level.WARN, "Geyserite ended with %d. It starts again in %d seconds.".formatted(code, pause.toSeconds()));
            state = State.WAITING;
            Thread.sleep(pause.toMillis());
            if (hasEverRun) {
                restarts++;
            }
        }
    }

    /** Starts the program and returns its exit code. */
    private int runOnce(List<String> command) throws Exception {
        // It is there as soon as players can join, whatever language the log has
        Path ready = host.folder().resolve("cache").resolve("health");
        Files.deleteIfExists(ready);
        ProcessBuilder builder =
                new ProcessBuilder(command).directory(host.folder().toFile()).redirectErrorStream(true);
        Map<String, String> variables = builder.environment();
        if (Files.exists(Path.of("/proc/self/oom_score_adj"))) {
            // If the machine runs out of memory, the kernel should end Geyserite and not the server
            variables.putIfAbsent("GEYSER_OOM_SCORE_ADJ", "1000");
        }
        // Otherwise it takes the limit of the container for its own, which is there for the server
        variables.putIfAbsent("GEYSER_MEMORY_LIMIT", "512m");
        Process started;
        synchronized (this) {
            if (stopping) {
                throw new InterruptedException();
            }
            try {
                started = process = builder.start();
            } catch (IOException e) {
                throw new Problem(whyItCannotStart(command.get(0), e));
            }
        }
        try (BufferedReader output = started.inputReader(StandardCharsets.UTF_8)) {
            Level level = Level.INFO;
            String line;
            while ((line = output.readLine()) != null) {
                level = print(line, level);
                if (readySince == 0 && Files.exists(ready)) {
                    readySince = System.nanoTime();
                    state = State.RUNNING;
                    host.log(Level.INFO, "Bedrock players can join on port " + port + ", UDP and TCP");
                }
            }
        } catch (IOException | UncheckedIOException e) {
            // As if it had ended, which the next line waits for
            started.destroy();
        }
        int code = started.waitFor();
        synchronized (this) {
            process = null;
        }
        return code;
    }

    /** Lines look like "[12:34:56 WARN] text". The ones without that belong to the one before. */
    private Level print(String line, Level before) {
        Level level = before;
        String text = line;
        int end = line.indexOf("] ");
        if (line.startsWith("[") && end > 10 && end < 16) {
            text = line.substring(end + 2);
            level = switch (line.substring(10, end)) {
                case "ERROR" -> Level.ERROR;
                case "WARN" -> Level.WARN;
                default -> Level.INFO;
            };
        }
        if (text.isBlank()) {
            return level;
        }
        host.log(level, text);
        Listener listener = this.listener;
        if (listener != null) {
            if (System.nanoTime() - listener.until < 0) {
                listener.answer.accept(text);
            } else {
                this.listener = null;
            }
        }
        return level;
    }

    private String whyItCannotStart(String program, IOException error) {
        Matcher number = ERROR_NUMBER.matcher(String.valueOf(error.getMessage()));
        String code = number.find() ? number.group(1) : "";
        boolean isWindows = System.getProperty("os.name").startsWith("Windows");
        // EPERM and EACCES. For Windows: denied, a virus scanner, and a policy
        if (List.of(isWindows ? new String[] {"5", "225", "1260"} : new String[] {"1", "13"}).contains(code)) {
            return "This machine does not let the server start " + Path.of(program).toAbsolutePath() + ". Geyserite is a"
                    + " program of its own, so it can't run like that. Either the host forbids programs, or this folder is on a"
                    + " disk without them (\"noexec\"). Ask the host. If programs may run in another folder, put the file there"
                    + " and its path into " + host.folder().resolve(Options.FILE).toAbsolutePath() + ", as program=/path/to/it";
        }
        return "Cannot start " + program + ": " + error.getMessage();
    }

    private synchronized boolean isStopping() {
        return stopping;
    }

    /** Asks it to stop, and waits for that. */
    void end() {
        Process running;
        synchronized (this) {
            stopping = true;
            running = process;
            if (running == null) {
                // It downloads something or waits for the next start
                interrupt();
            }
        }
        try {
            if (running != null) {
                // The same on every system, which signals aren't
                closeInput(running);
                if (!running.waitFor(timing.shutdown().toMillis(), TimeUnit.MILLISECONDS)) {
                    host.log(Level.WARN, "Geyserite does not stop, so it is killed");
                    running.destroyForcibly().waitFor();
                }
            }
            // Its last lines
            join(TimeUnit.SECONDS.toMillis(2));
        } catch (InterruptedException e) {
            if (running != null) {
                running.destroyForcibly();
            }
            Thread.currentThread().interrupt();
        }
    }

    private static void closeInput(Process process) {
        try {
            process.getOutputStream().close();
        } catch (IOException e) {
            // It has ended already
        }
    }

    /** Runs a command of Geyserite. Returns whether it could. Without an answer, it is only in the log. */
    synchronized boolean send(String command, Consumer<String> answer) {
        if (process == null || state != State.RUNNING) {
            return false;
        }
        listener = answer == null ? null : new Listener(answer, System.nanoTime() + ANSWER_TIME);
        try {
            OutputStream input = process.getOutputStream();
            input.write((command + "\n").getBytes(StandardCharsets.UTF_8));
            input.flush();
            return true;
        } catch (IOException e) {
            return false;
        }
    }

    State state() {
        return state;
    }

    /** How it is, in one line. */
    String describe() {
        return switch (state) {
            case PREPARING -> "gets ready to start";
            case STARTING -> "starts";
            case WAITING -> "ended unexpectedly and starts again soon";
            case STOPPED -> "is stopped";
            case FAILED -> "does not run. The reason is in the log";
            case RUNNING -> "has been running for " + time(Duration.ofNanos(System.nanoTime() - readySince)) + process()
                    + ". Bedrock players join on port " + port
                    + (restarts > 0 ? ". It was started again after a crash " + restarts + " times" : "");
        };
    }

    private static String time(Duration time) {
        return time.toHours() > 0
                ? time.toHours() + " h " + time.toMinutesPart() + " min"
                : time.toMinutes() > 0 ? time.toMinutes() + " min" : time.toSeconds() + " s";
    }

    /** Which one it is, and what it has in memory where the system says that in a file. */
    private String process() {
        long id;
        synchronized (this) {
            if (process == null) {
                return "";
            }
            id = process.pid();
        }
        String memory = "";
        try {
            for (String line : Files.readAllLines(Path.of("/proc/" + id + "/status"))) {
                if (line.startsWith("VmRSS:")) {
                    memory = " with " + Long.parseLong(line.replaceAll("\\D", "")) / 1024 + " MiB of memory";
                }
            }
        } catch (IOException | NumberFormatException e) {
            // Not on this system
        }
        return ", as process " + id + memory;
    }
}
