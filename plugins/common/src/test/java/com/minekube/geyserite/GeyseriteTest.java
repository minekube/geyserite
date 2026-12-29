package com.minekube.geyserite;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.CountDownLatch;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The life of the program, from the start of the server to its end. */
class GeyseriteTest {
    private static final JavaServer SERVER = new JavaServer("", 25565, false);
    private static final Timing FAST = new Timing(
            Duration.ofSeconds(10), Duration.ofMillis(20), Duration.ofMillis(50), Duration.ofMinutes(1), 3, 4);

    @TempDir
    Path plugins;

    private TestHost host;
    private Geyserite geyserite;
    private final List<String> answers = new CopyOnWriteArrayList<>();

    @BeforeEach
    void prepare() throws Exception {
        host = new TestHost(plugins);
    }

    @AfterEach
    void stop() throws Exception {
        if (geyserite != null) {
            geyserite.stop();
        }
        TestHost.clean(plugins);
    }

    private void start(String how) {
        start(how, FAST);
    }

    private void start(String how, Timing timing) {
        geyserite = new Geyserite(host, timing, () -> FakeGeyserite.command(how));
        geyserite.start(SERVER);
    }

    private void command(String... words) {
        answers.clear();
        geyserite.command(words, false, answers::add);
    }

    private void answers(String part) {
        host.await("the answer " + part, () -> answers.stream().anyMatch(line -> line.contains(part)));
    }

    private boolean hasEnded(long process) {
        return ProcessHandle.of(process).map(it -> !it.isAlive()).orElse(true);
    }

    private long process() {
        command("status");
        return Long.parseLong(answers.get(0).replaceAll(".* as process (\\d+).*", "$1"));
    }

    @Test
    void startsAndStops() throws Exception {
        start("usual");
        host.await("INFO Bedrock players can join on port 19132, UDP and TCP");
        assertTrue(Files.readString(host.folder().resolve("arguments")).contains("--java.port=25565"));
        assertEquals(1, host.count("INFO Loading Geyserite"));
        long process = process();
        geyserite.stop();
        assertTrue(Files.exists(host.folder().resolve("stopped")), "it was killed");
        assertTrue(hasEnded(process));
        assertEquals("INFO Shutting down", host.log.get(host.log.size() - 1));
        command();
        answers("is stopped");
        // Again is no problem
        geyserite.stop();
    }

    @Test
    void killsWhatDoesNotStop() {
        start("stubborn", new Timing(
                Duration.ofMillis(300), Duration.ofMillis(20), Duration.ofMillis(50), Duration.ofMinutes(1), 3, 4));
        host.await("Bedrock players can join");
        long process = process();
        geyserite.stop();
        assertEquals(1, host.count("WARN Geyserite does not stop, so it is killed"));
        assertTrue(hasEnded(process));
    }

    @Test
    void startsAgainAfterACrash() {
        start("usual");
        host.await("Bedrock players can join");
        command("crash");
        host.await("WARN Geyserite ended with 3. It starts again in 0 seconds.");
        host.await("the second start", () -> host.count("Bedrock players can join") == 2);
        command("status");
        answers("started again after a crash 1 times");
    }

    @Test
    void givesUpIfItCrashesAgainAndAgain() {
        start("usual");
        for (int start = 1; start <= FAST.crashes(); start++) {
            int starts = start;
            host.await("start " + start, () -> host.count("Bedrock players can join on") == starts);
            command("crash");
        }
        host.await("ERROR Geyserite ended 4 times in a row, the last time with 3.");
        command("status");
        answers("does not run");
        // Somebody has repaired it
        command("restart");
        answers("Geyserite starts");
        host.await("another start", () -> host.count("Bedrock players can join on") == 5);
    }

    @Test
    void saysWhyItDoesNotStart() {
        start("broken");
        host.await("ERROR Geyserite does not start. The reason is above.");
        assertEquals(3, host.count("ERROR Address already in use"));
        assertEquals(3, host.count("ERROR and a second line about it"));
        assertEquals(1, host.count("Java players can."));
        assertEquals(0, host.count("Bedrock players can join"));
        command("list");
        answers("Geyserite doesn't run, so it can't do that");
    }

    @Test
    void doesNotRepeatWhatNeverWorks() {
        start("other-version");
        host.await("ERROR The program does not know the arguments of this plugin");
        assertEquals(1, host.count("Loading Geyserite"));
    }

    @Test
    void staysStoppedIfItWasAskedTo() {
        start("usual");
        host.await("Bedrock players can join");
        command("quit");
        host.await("INFO Geyserite was stopped. Use /geyserite start to start it again.");
        command("start");
        answers("Geyserite starts");
        host.await("the second start", () -> host.count("Bedrock players can join") == 2);
        command("start");
        answers("Geyserite already runs");
        command("stop");
        answers("Geyserite is stopped");
        assertEquals(2, host.count("Bedrock players can join"));
    }

    @Test
    void answersCommands() {
        start("usual");
        host.await("Bedrock players can join");
        command("list");
        answers("Online Players (1): Jürgen");
        command("one", "two\ngeyser crash");
        answers("Unknown: geyser one two geyser crash");
        assertEquals(0, host.count("Geyserite ended"));

        answers.clear();
        geyserite.command(new String[] {"list"}, true, answers::add);
        host.await("the log", () -> host.count("INFO Online Players") == 2);
        assertEquals(List.of(), answers, "the console shows the log anyway");
        command("x".repeat(2000));
        answers("can't do that");
    }

    @Test
    void startsAgainWithTheConfigAsItIsNow() throws Exception {
        start("usual");
        host.await("Bedrock players can join on port 19132");
        Files.writeString(host.folder().resolve("config.yml"), "bedrock:\n  port: 29000\n");
        command("reload");
        answers("Geyserite starts");
        host.await("Bedrock players can join on port 29000");
        assertEquals(1, host.count("INFO Shutting down"));
    }

    @Test
    void saysWhyItDoesNotBelongHere() {
        geyserite = new Geyserite(host, FAST, List::of);
        geyserite.refuse("Only on the proxy.");
        assertEquals(1, host.count("ERROR Only on the proxy."));
        command("status");
        answers("does not run. Only on the proxy.");
        command("restart");
        answers("Only on the proxy.");
    }

    @Test
    void stopsBeforeItHasStarted() throws Exception {
        CountDownLatch downloads = new CountDownLatch(1);
        geyserite = new Geyserite(host, FAST, () -> {
            downloads.countDown();
            Thread.sleep(60_000);
            return List.of();
        });
        command("restart");
        answers("Geyserite starts with the server");
        command("status");
        answers("waits until the server has started");
        geyserite.start(SERVER);
        downloads.await();
        command("status");
        answers("gets ready to start");
        geyserite.stop();
        command("status");
        answers("is stopped");
        assertEquals(List.of(), host.log);
    }

    @Test
    void stopsWhileItWaitsAfterACrash() {
        start("broken", new Timing(
                Duration.ofSeconds(10), Duration.ofMinutes(1), Duration.ofMinutes(1), Duration.ofMinutes(1), 3, 4));
        host.await("It starts again in 60 seconds");
        host.await("the pause", () -> geyserite.run().state() == Run.State.WAITING);
        geyserite.stop();
        assertEquals(Run.State.STOPPED, geyserite.run().state());
        assertEquals(1, host.count("Loading Geyserite"));
    }

    @Test
    void leavesTheServerToGeyser() {
        host.hasGeyser = true;
        start("usual");
        host.await("ERROR Geyser is installed as well");
        host.await("the end", () -> geyserite.run().state() == Run.State.FAILED);
        assertEquals(1, host.log.size());
        assertEquals(0, host.count("Loading Geyserite"));
    }

    @Test
    void saysWhatToDoIfProgramsAreForbidden() throws Exception {
        Path program = Files.writeString(plugins.resolve("not-executable"), "");
        geyserite = new Geyserite(host, FAST, () -> List.of(program.toString()));
        geyserite.start(SERVER);
        boolean isWindows = System.getProperty("os.name").startsWith("Windows");
        // Windows only knows files that are no programs
        host.await(isWindows ? "ERROR Cannot start " : "ERROR This machine does not let the server start " + program);
        host.await("Java players can.");
    }

    @Test
    void waitsLongerAfterEachCrash() {
        List<Long> pauses = List.of(1, 2, 3, 7, 8, 1000).stream()
                .map(failures -> Timing.USUAL.pauseAfter(failures).toSeconds())
                .toList();
        assertEquals(List.of(1L, 2L, 4L, 60L, 60L, 60L), pauses);
    }

    @Test
    void suggestsCommands() {
        assertEquals(List.of("status", "stop", "start"), Commands.suggest(new String[] {"ST"}));
        assertTrue(Commands.suggest(new String[0]).contains("restart"));
        assertFalse(Commands.suggest(new String[] {""}).isEmpty());
        assertEquals(List.of(), Commands.suggest(new String[] {"list", ""}));
    }
}
