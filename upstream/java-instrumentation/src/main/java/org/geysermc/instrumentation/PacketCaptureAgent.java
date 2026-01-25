package org.geysermc.instrumentation;

import net.bytebuddy.agent.builder.AgentBuilder;
import net.bytebuddy.implementation.MethodDelegation;
import net.bytebuddy.matcher.ElementMatchers;

import java.lang.instrument.Instrumentation;

/**
 * Java agent for capturing packet timelines from Geyser
 *
 * Hooks into Geyser's packet handlers to record packets in JSONL format
 * compatible with Geyserite's packet capture format.
 */
public class PacketCaptureAgent {

    public static void premain(String agentArgs, Instrumentation inst) {
        System.out.println("[PacketCapture] Java agent loaded");

        // Parse agent arguments
        String outputDir = agentArgs != null && !agentArgs.isEmpty() ? agentArgs : "captures/java-geyser";
        PacketCaptureWriter.initialize(outputDir);

        System.out.println("[PacketCapture] Output directory: " + outputDir);

        // Instrument GeyserSession.sendUpstreamPacket() for P→C Bedrock packets
        new AgentBuilder.Default()
            .type(ElementMatchers.named("org.geysermc.geyser.session.GeyserSession"))
            .transform((builder, typeDescription, classLoader, module, protectionDomain) -> {
                System.out.println("[PacketCapture] Instrumenting GeyserSession for Bedrock packets");
                return builder
                    .method(ElementMatchers.named("sendUpstreamPacket")
                        .and(ElementMatchers.takesArguments(1)))
                    .intercept(MethodDelegation.to(BedrockPacketInterceptor.class));
            })
            .installOn(inst);

        // Instrument GeyserSession.sendDownstreamGamePacket() for P→S Java packets
        new AgentBuilder.Default()
            .type(ElementMatchers.named("org.geysermc.geyser.session.GeyserSession"))
            .transform((builder, typeDescription, classLoader, module, protectionDomain) -> {
                System.out.println("[PacketCapture] Instrumenting GeyserSession for Java packets");
                return builder
                    .method(ElementMatchers.named("sendDownstreamGamePacket")
                        .and(ElementMatchers.takesArguments(1)))
                    .intercept(MethodDelegation.to(JavaPacketInterceptor.class));
            })
            .installOn(inst);

        System.out.println("[PacketCapture] Instrumentation complete");

        // Register shutdown hook to flush captures
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            System.out.println("[PacketCapture] Flushing captures...");
            PacketCaptureWriter.shutdown();
        }));
    }
}
