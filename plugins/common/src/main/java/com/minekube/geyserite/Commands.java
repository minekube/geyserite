package com.minekube.geyserite;

import java.util.List;
import java.util.Locale;
import java.util.function.Consumer;
import java.util.stream.Stream;

/** What /geyserite does. It is the same on every server. */
final class Commands {
    private static final List<String> OWN = List.of("status", "restart", "stop", "start", "version", "help");
    /** Of Geyserite itself. There are more, and they work as well. */
    private static final List<String> OF_THE_PROGRAM = List.of("list", "connectiontest", "dump", "nethernet", "profile");
    /** More than any command needs */
    private static final int LONGEST = 1000;

    private Commands() {}

    static void run(Geyserite geyserite, String[] words, boolean seesLog, Consumer<String> answer) {
        String name = words.length == 0 ? "status" : words[0].toLowerCase(Locale.ROOT);
        Run run = geyserite.run();
        switch (name) {
            case "status" -> answer.accept("Geyserite " + Programs.version() + " " + (geyserite.refusal() != null
                    ? "does not run. " + geyserite.refusal()
                    : run == null ? "waits until the server has started" : run.describe()));
            // It reads the config again, and which port the server has
            case "restart", "reload", "start" -> later(() -> {
                if (name.equals("start") && run != null && run.state() == Run.State.RUNNING) {
                    answer.accept("Geyserite already runs");
                } else {
                    answer.accept(geyserite.refusal() != null
                            ? geyserite.refusal()
                            : geyserite.restart() ? "Geyserite starts" : "Geyserite starts with the server");
                }
            });
            case "stop" -> later(() -> {
                geyserite.stop();
                answer.accept("Geyserite is stopped");
            });
            case "help" -> {
                answer.accept("/geyserite status: whether Bedrock players can join");
                answer.accept("/geyserite restart: starts it again with the config as it is now. Bedrock players have to join again");
                answer.accept("/geyserite stop, start: until the next start of the server");
                answer.accept("/geyserite " + String.join(", ", OF_THE_PROGRAM) + ": commands of Geyserite itself");
            }
            default -> {
                // Control characters would be more commands
                String command = String.join(" ", words).replaceAll("\\p{Cntrl}", " ").strip();
                boolean sent = run != null && command.length() <= LONGEST && run.send("geyser " + command, seesLog ? null : answer);
                if (!sent && name.equals("version")) {
                    answer.accept("Geyserite " + Programs.version());
                } else if (!sent) {
                    answer.accept("Geyserite doesn't run, so it can't do that. See /geyserite status");
                }
            }
        }
    }

    static List<String> suggest(String[] words) {
        if (words.length > 1) {
            return List.of();
        }
        String typed = words.length == 0 ? "" : words[0].toLowerCase(Locale.ROOT);
        return Stream.concat(OWN.stream(), OF_THE_PROGRAM.stream()).filter(name -> name.startsWith(typed)).toList();
    }

    /** It waits until the players are gone, and the server should not. */
    private static void later(Runnable task) {
        Thread thread = new Thread(task, "Geyserite command");
        thread.setDaemon(true);
        thread.start();
    }
}
