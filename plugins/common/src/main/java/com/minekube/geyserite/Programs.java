package com.minekube.geyserite;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URI;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.DirectoryStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.HexFormat;
import java.util.Properties;

/**
 * The program that belongs to this version of the plugin. It is downloaded once, and only a file with the checksum that
 * is in the plugin ever runs.
 */
final class Programs {
    private static final String RELEASES = "https://github.com/minekube/geyserite/releases/download/v";
    private static final int CONNECT_TIMEOUT = 15_000;
    private static final int READ_TIMEOUT = 30_000;
    private static final int ATTEMPTS = 3;

    private final Properties pins;
    private final String target;
    private final Path folder;
    private final String releases;
    private final Host host;

    Programs(Host host) throws Problem {
        this(host, pins(), Machine.target(), RELEASES);
    }

    Programs(Host host, Properties pins, String target, String releases) {
        this.host = host;
        this.pins = pins;
        this.target = target;
        this.folder = host.folder().resolve("bin");
        this.releases = releases;
    }

    static Properties pins() {
        Properties pins = new Properties();
        try (InputStream input = Programs.class.getResourceAsStream("programs.properties")) {
            pins.load(input);
        } catch (IOException e) {
            throw new IllegalStateException("The plugin is broken", e);
        }
        return pins;
    }

    static String version() {
        return pins().getProperty("version");
    }

    /** The name in a release. */
    private String asset() {
        return "geyserite-" + target + suffix();
    }

    private String suffix() {
        return target.startsWith("windows") ? ".exe" : "";
    }

    /** Returns the program, ready to start. Downloads it if it isn't there. */
    Path find() throws Problem, IOException {
        String version = pins.getProperty("version");
        String checksum = pins.getProperty(target + ".sha256");
        if (checksum == null) {
            throw new Problem("This build of the plugin belongs to no released program for " + target + ". Build that"
                    + " program and set \"program\" in " + host.folder().resolve(Options.FILE) + ".");
        }
        long size = Long.parseLong(pins.getProperty(target + ".size"));
        Files.createDirectories(folder);
        Path program = folder.resolve("geyserite-" + version + "-" + target + suffix());
        if (!matches(program, size, checksum)) {
            // Somebody put it there by hand, with the name it has in the release
            Path given = folder.resolve(asset());
            if (matches(given, size, checksum)) {
                move(given, program);
            } else {
                download(releases + version + "/" + asset(), program, size, checksum);
            }
        }
        // For the user of the server only
        if (!program.toFile().setExecutable(true)) {
            host.log(Host.Level.WARN, "Cannot make " + program + " executable");
        }
        removeOthers(program);
        return program;
    }

    private void download(String address, Path program, long size, String checksum) throws Problem, IOException {
        host.log(Host.Level.INFO, "Downloading the program, %d MB, once for this version: %s"
                .formatted(Math.round(size / 1e6), address));
        String reason = "";
        for (int attempt = 0; attempt < ATTEMPTS; attempt++) {
            Path part = Files.createTempFile(folder, "download", ".part");
            try {
                String received = fetch(address, part, size);
                if (received.equals(checksum)) {
                    move(part, program);
                    return;
                }
                reason = "the file has another checksum than the one that belongs to this version";
            } catch (IOException e) {
                if (Thread.currentThread().isInterrupted()) {
                    throw e;
                }
                reason = e.toString();
            } finally {
                Files.deleteIfExists(part);
            }
        }
        throw new Problem("Cannot download the program: " + reason + ". Download " + address + " yourself, put the file"
                + " into " + folder.toAbsolutePath() + " and use /geyserite restart. Behind a proxy, Java needs"
                + " -Dhttps.proxyHost and -Dhttps.proxyPort.");
    }

    /** Returns the checksum of what it got. */
    private static String fetch(String address, Path to, long size) throws IOException {
        HttpURLConnection connection = (HttpURLConnection) URI.create(address).toURL().openConnection();
        connection.setConnectTimeout(CONNECT_TIMEOUT);
        connection.setReadTimeout(READ_TIMEOUT);
        connection.setRequestProperty("User-Agent", "geyserite-plugin");
        try {
            int status = connection.getResponseCode();
            if (status != HttpURLConnection.HTTP_OK) {
                throw new IOException("the answer is status " + status);
            }
            MessageDigest sum = sha256();
            byte[] buffer = new byte[1 << 16];
            long received = 0;
            try (InputStream input = connection.getInputStream();
                    OutputStream output = Files.newOutputStream(to)) {
                int read;
                while ((read = input.read(buffer)) >= 0) {
                    received += read;
                    if (received > size) {
                        throw new IOException("the file is larger than " + size + " bytes");
                    }
                    sum.update(buffer, 0, read);
                    output.write(buffer, 0, read);
                }
            }
            return HexFormat.of().formatHex(sum.digest());
        } finally {
            connection.disconnect();
        }
    }

    private static boolean matches(Path file, long size, String checksum) throws IOException {
        if (!Files.isRegularFile(file) || Files.size(file) != size) {
            return false;
        }
        MessageDigest sum = sha256();
        byte[] buffer = new byte[1 << 16];
        try (InputStream input = Files.newInputStream(file)) {
            int read;
            while ((read = input.read(buffer)) >= 0) {
                sum.update(buffer, 0, read);
            }
        }
        return HexFormat.of().formatHex(sum.digest()).equals(checksum);
    }

    /** So that nobody ever sees half a program. */
    private static void move(Path from, Path to) throws IOException {
        try {
            Files.move(from, to, StandardCopyOption.ATOMIC_MOVE);
        } catch (AtomicMoveNotSupportedException e) {
            Files.move(from, to, StandardCopyOption.REPLACE_EXISTING);
        }
    }

    /** Removes the programs of other versions, and nothing that somebody else has put there. */
    private void removeOthers(Path program) {
        try (DirectoryStream<Path> files = Files.newDirectoryStream(folder)) {
            for (Path file : files) {
                String name = file.getFileName().toString();
                boolean isOurs = name.matches("geyserite-\\d+\\.\\d+\\.\\d+\\S*-(linux|darwin|windows)-\\S+")
                        || name.matches("download\\d+\\.part");
                if (isOurs && !file.equals(program)) {
                    Files.deleteIfExists(file);
                }
            }
        } catch (IOException e) {
            // Windows keeps a program that still runs. The next start tries it again.
            host.log(Host.Level.INFO, "An older program is still there: " + e.getMessage());
        }
    }

    private static MessageDigest sha256() {
        try {
            return MessageDigest.getInstance("SHA-256");
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException("Every Java has SHA-256", e);
        }
    }
}
