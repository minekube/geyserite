package dev.geyserite.agent;

import net.bytebuddy.agent.builder.AgentBuilder;
import net.bytebuddy.asm.Advice;
import net.bytebuddy.matcher.ElementMatchers;

import java.io.*;
import java.lang.instrument.Instrumentation;
import java.nio.file.*;
import java.time.Instant;
import java.time.format.DateTimeFormatter;
import java.util.Base64;
import java.util.concurrent.*;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;

/**
 * Java Agent for capturing packets from Java Geyser with full raw bytes.
 *
 * Usage: java -javaagent:java-packet-agent.jar -jar Geyser-Standalone.jar
 *
 * Output: captures/java-geyser/java_session_{timestamp}.jsonl
 */
public class PacketCaptureAgent {

    private static final Gson GSON = new GsonBuilder().create();
    private static final ConcurrentLinkedQueue<PacketEntry> packetQueue = new ConcurrentLinkedQueue<>();
    private static volatile BufferedWriter writer;
    private static volatile long sessionStartNanos;
    private static volatile String outputPath;
    private static final ScheduledExecutorService flushExecutor = Executors.newSingleThreadScheduledExecutor();

    public static void premain(String args, Instrumentation inst) {
        System.out.println("[PacketCapture] Java Packet Capture Agent starting...");

        // Initialize output
        initializeOutput();

        // Install Bedrock packet interceptors
        installBedrockInterceptors(inst);

        // Install Java packet interceptors
        installJavaInterceptors(inst);

        // Start flush thread
        flushExecutor.scheduleAtFixedRate(PacketCaptureAgent::flushPackets, 1, 1, TimeUnit.SECONDS);

        // Add shutdown hook
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            System.out.println("[PacketCapture] Shutting down, flushing remaining packets...");
            flushPackets();
            try {
                if (writer != null) writer.close();
            } catch (IOException e) {
                e.printStackTrace();
            }
        }));

        System.out.println("[PacketCapture] Agent installed successfully. Output: " + outputPath);
    }

    private static void initializeOutput() {
        sessionStartNanos = System.nanoTime();
        String timestamp = DateTimeFormatter.ofPattern("yyyyMMdd_HHmmss")
            .format(Instant.now().atZone(java.time.ZoneId.systemDefault()));

        Path capturesDir = Paths.get("captures", "java-geyser-raw");
        try {
            Files.createDirectories(capturesDir);
            outputPath = capturesDir.resolve("java_geyser_" + timestamp + ".jsonl").toString();
            writer = new BufferedWriter(new FileWriter(outputPath));
        } catch (IOException e) {
            System.err.println("[PacketCapture] Failed to create output file: " + e.getMessage());
            outputPath = null;
        }
    }

    private static void installBedrockInterceptors(Instrumentation inst) {
        try {
            new AgentBuilder.Default()
                .with(AgentBuilder.RedefinitionStrategy.RETRANSFORMATION)
                .type(ElementMatchers.named("org.geysermc.geyser.session.GeyserSession"))
                .transform((builder, typeDescription, classLoader, module, protectionDomain) ->
                    builder
                        // Intercept sendUpstreamPacket (Geyser -> Bedrock client)
                        .method(ElementMatchers.named("sendUpstreamPacket"))
                        .intercept(Advice.to(BedrockEgressAdvice.class))
                        // Intercept sendDownstreamPacket (Geyser -> Java server)
                        .method(ElementMatchers.named("sendDownstreamPacket"))
                        .intercept(Advice.to(JavaEgressAdvice.class))
                )
                .installOn(inst);

            System.out.println("[PacketCapture] Installed GeyserSession interceptors");
        } catch (Exception e) {
            System.err.println("[PacketCapture] Failed to install GeyserSession interceptors: " + e.getMessage());
        }

        // Intercept BedrockPacketHandler for incoming Bedrock packets
        try {
            new AgentBuilder.Default()
                .with(AgentBuilder.RedefinitionStrategy.RETRANSFORMATION)
                .type(ElementMatchers.named("org.geysermc.geyser.session.UpstreamSession"))
                .transform((builder, typeDescription, classLoader, module, protectionDomain) ->
                    builder
                        .method(ElementMatchers.named("handle"))
                        .intercept(Advice.to(BedrockIngressAdvice.class))
                )
                .installOn(inst);

            System.out.println("[PacketCapture] Installed UpstreamSession interceptors");
        } catch (Exception e) {
            System.err.println("[PacketCapture] Failed to install UpstreamSession interceptors: " + e.getMessage());
        }
    }

    private static void installJavaInterceptors(Instrumentation inst) {
        // Intercept incoming Java packets
        try {
            new AgentBuilder.Default()
                .with(AgentBuilder.RedefinitionStrategy.RETRANSFORMATION)
                .type(ElementMatchers.nameContains("PacketHandler").or(ElementMatchers.nameContains("SessionAdapter")))
                .transform((builder, typeDescription, classLoader, module, protectionDomain) ->
                    builder
                        .method(ElementMatchers.named("packetReceived"))
                        .intercept(Advice.to(JavaIngressAdvice.class))
                )
                .installOn(inst);

            System.out.println("[PacketCapture] Installed Java packet interceptors");
        } catch (Exception e) {
            System.err.println("[PacketCapture] Failed to install Java interceptors: " + e.getMessage());
        }
    }

    public static void recordPacket(String direction, String protocol, int packetId,
                                     String packetName, String state, byte[] data) {
        if (outputPath == null) return;

        long timestampUs = (System.nanoTime() - sessionStartNanos) / 1000;

        PacketEntry entry = new PacketEntry();
        entry.ts = timestampUs;
        entry.dir = direction;
        entry.proto = protocol;
        entry.id = packetId;
        entry.name = packetName;
        entry.state = state;
        entry.size = data != null ? data.length : 0;
        entry.data = data != null ? Base64.getEncoder().encodeToString(data) : null;

        packetQueue.add(entry);
    }

    private static void flushPackets() {
        if (writer == null) return;

        PacketEntry entry;
        while ((entry = packetQueue.poll()) != null) {
            try {
                writer.write(GSON.toJson(entry));
                writer.newLine();
            } catch (IOException e) {
                System.err.println("[PacketCapture] Failed to write packet: " + e.getMessage());
            }
        }

        try {
            writer.flush();
        } catch (IOException e) {
            System.err.println("[PacketCapture] Failed to flush: " + e.getMessage());
        }
    }

    // Packet entry for JSON serialization
    static class PacketEntry {
        long ts;
        String dir;
        String proto;
        int id;
        String name;
        String state;
        int size;
        String data; // Base64 encoded
    }
}
