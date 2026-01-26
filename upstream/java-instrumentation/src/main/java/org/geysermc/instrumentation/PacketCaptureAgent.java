package org.geysermc.instrumentation;

import net.bytebuddy.agent.builder.AgentBuilder;
import net.bytebuddy.implementation.MethodDelegation;
import net.bytebuddy.matcher.ElementMatchers;

import java.lang.instrument.Instrumentation;

/**
 * Java agent for capturing packet timelines from Geyser with RAW BYTES
 *
 * Captures all 4 directions:
 * - C→P: Client to Proxy (incoming Bedrock)
 * - P→C: Proxy to Client (outgoing Bedrock)
 * - P→S: Proxy to Server (outgoing Java)
 * - S→P: Server to Proxy (incoming Java)
 */
public class PacketCaptureAgent {

    public static void premain(String agentArgs, Instrumentation inst) {
        System.out.println("[PacketCapture] ========================================");
        System.out.println("[PacketCapture] Java Geyser Packet Capture Agent v2.0");
        System.out.println("[PacketCapture] Capturing RAW PACKET BYTES");
        System.out.println("[PacketCapture] ========================================");

        // Parse agent arguments
        String outputDir = agentArgs != null && !agentArgs.isEmpty() ? agentArgs : "captures/java-geyser-raw";
        PacketCaptureWriter.initialize(outputDir);

        System.out.println("[PacketCapture] Output directory: " + outputDir);

        // === BEDROCK PACKETS ===

        // P→C: Intercept BedrockServerSession.sendPacket() - catches ALL outgoing Bedrock packets
        // This is the low-level method that all packets go through, including:
        // - StartGamePacket (sent via UpstreamSession.sendPacket)
        // - BiomeDefinitionListPacket
        // - NetworkSettingsPacket
        // - All packets sent via GeyserSession.sendUpstreamPacket
        new AgentBuilder.Default()
            .with(AgentBuilder.RedefinitionStrategy.RETRANSFORMATION)
            .type(ElementMatchers.named("org.cloudburstmc.protocol.bedrock.BedrockServerSession"))
            .transform((builder, typeDescription, classLoader, module, protectionDomain) -> {
                System.out.println("[PacketCapture] Hooking BedrockServerSession.sendPacket (P→C Bedrock - ALL packets)");
                return builder
                    .method(ElementMatchers.named("sendPacket")
                        .and(ElementMatchers.takesArguments(1)))
                    .intercept(MethodDelegation.to(BedrockPacketInterceptor.class));
            })
            .installOn(inst);

        // Also hook sendPacketImmediately for packets sent with immediate flag
        new AgentBuilder.Default()
            .with(AgentBuilder.RedefinitionStrategy.RETRANSFORMATION)
            .type(ElementMatchers.named("org.cloudburstmc.protocol.bedrock.BedrockServerSession"))
            .transform((builder, typeDescription, classLoader, module, protectionDomain) -> {
                System.out.println("[PacketCapture] Hooking BedrockServerSession.sendPacketImmediately (P→C Bedrock)");
                return builder
                    .method(ElementMatchers.named("sendPacketImmediately")
                        .and(ElementMatchers.takesArguments(1)))
                    .intercept(MethodDelegation.to(BedrockPacketInterceptor.class));
            })
            .installOn(inst);

        // C→P: Intercept upstream packet handling
        // Hook into BedrockPacketHandler.handle() methods
        new AgentBuilder.Default()
            .with(AgentBuilder.RedefinitionStrategy.RETRANSFORMATION)
            .type(ElementMatchers.nameContains("UpstreamPacketHandler"))
            .transform((builder, typeDescription, classLoader, module, protectionDomain) -> {
                System.out.println("[PacketCapture] Hooking UpstreamPacketHandler (C→P Bedrock)");
                return builder
                    .method(ElementMatchers.named("handle"))
                    .intercept(MethodDelegation.to(BedrockIngressInterceptor.class));
            })
            .installOn(inst);

        // === JAVA PACKETS ===

        // P→S: Intercept GeyserSession.sendDownstreamGamePacket()
        new AgentBuilder.Default()
            .with(AgentBuilder.RedefinitionStrategy.RETRANSFORMATION)
            .type(ElementMatchers.named("org.geysermc.geyser.session.GeyserSession"))
            .transform((builder, typeDescription, classLoader, module, protectionDomain) -> {
                System.out.println("[PacketCapture] Hooking sendDownstreamGamePacket (P→S Java)");
                return builder
                    .method(ElementMatchers.named("sendDownstreamGamePacket")
                        .and(ElementMatchers.takesArguments(1)))
                    .intercept(MethodDelegation.to(JavaPacketInterceptor.class));
            })
            .installOn(inst);

        // S→P: Intercept incoming Java packets
        // Hook into GeyserSessionAdapter.packetReceived()
        new AgentBuilder.Default()
            .with(AgentBuilder.RedefinitionStrategy.RETRANSFORMATION)
            .type(ElementMatchers.named("org.geysermc.geyser.session.GeyserSessionAdapter"))
            .transform((builder, typeDescription, classLoader, module, protectionDomain) -> {
                System.out.println("[PacketCapture] Hooking GeyserSessionAdapter.packetReceived (S→P Java)");
                return builder
                    .method(ElementMatchers.named("packetReceived"))
                    .intercept(MethodDelegation.to(JavaIngressInterceptor.class));
            })
            .installOn(inst);

        System.out.println("[PacketCapture] Instrumentation complete - all 4 directions hooked");
        System.out.println("[PacketCapture] ========================================");

        // Register shutdown hook to flush captures
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            System.out.println("[PacketCapture] Flushing captures...");
            PacketCaptureWriter.shutdown();
        }));
    }
}
