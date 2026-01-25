package org.geysermc.instrumentation;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;

import java.io.BufferedWriter;
import java.io.File;
import java.io.FileWriter;
import java.io.IOException;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Writes packet captures to JSONL files
 *
 * One file per session, matching Rust Geyserite's format
 */
public class PacketCaptureWriter {
    private static final Gson GSON = new GsonBuilder().create();
    private static String outputDirectory;
    private static final Map<String, SessionWriter> sessions = new ConcurrentHashMap<>();
    private static long startTime = System.nanoTime();

    public static void initialize(String outputDir) {
        outputDirectory = outputDir;
        new File(outputDir).mkdirs();
        System.out.println("[PacketCapture] Initialized with output dir: " + outputDir);
    }

    public static void capturePacket(String sessionId, PacketEntry packet) {
        if (outputDirectory == null) {
            return; // Not initialized
        }

        SessionWriter writer = sessions.computeIfAbsent(sessionId, SessionWriter::new);
        writer.write(packet);
    }

    public static void shutdown() {
        for (SessionWriter writer : sessions.values()) {
            writer.close();
        }
        sessions.clear();
    }

    /**
     * Get relative timestamp in microseconds from start
     */
    public static long getTimestamp() {
        return (System.nanoTime() - startTime) / 1000;
    }

    private static class SessionWriter {
        private final BufferedWriter writer;
        private final String filePath;
        private int packetCount = 0;

        SessionWriter(String sessionId) {
            String timestamp = new SimpleDateFormat("yyyyMMdd_HHmmss").format(new Date());
            this.filePath = outputDirectory + "/" + sessionId + "_" + timestamp + ".jsonl";

            try {
                File file = new File(filePath);
                file.getParentFile().mkdirs();
                this.writer = new BufferedWriter(new FileWriter(file, true));
                System.out.println("[PacketCapture] Created capture file: " + filePath);
            } catch (IOException e) {
                throw new RuntimeException("Failed to create capture file: " + filePath, e);
            }
        }

        synchronized void write(PacketEntry packet) {
            try {
                String json = GSON.toJson(packet);
                writer.write(json);
                writer.newLine();
                writer.flush(); // Flush after each packet to ensure data is written
                packetCount++;

                if (packetCount % 10 == 0) {
                    System.out.println("[PacketCapture] Wrote " + packetCount + " packets to " + filePath);
                }
            } catch (IOException e) {
                System.err.println("[PacketCapture] Failed to write packet: " + e.getMessage());
            }
        }

        synchronized void close() {
            try {
                writer.close();
                System.out.println("[PacketCapture] Closed " + filePath + " (" + packetCount + " packets)");
            } catch (IOException e) {
                System.err.println("[PacketCapture] Failed to close writer: " + e.getMessage());
            }
        }
    }
}
