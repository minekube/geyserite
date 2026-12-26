package dev.geyserite.agent;

import java.lang.instrument.Instrumentation;

/**
 * Fail-closed compatibility stub for the retired raw packet capture agent.
 *
 * <p>The former implementation persisted complete packet payloads, including
 * login and identity material. A Java capture agent may be restored only after
 * it emits reviewed trace-v2 metadata and scans every record before output.</p>
 */
public final class PacketCaptureAgent {

    private static final String DISABLED =
        "legacy raw Java packet capture is disabled; see crates/geyserite-debug/README.md";

    private PacketCaptureAgent() {
    }

    /** Abort before any output file or interceptor is created. */
    public static void premain(String args, Instrumentation instrumentation) {
        throw new IllegalStateException(DISABLED);
    }

    /** Fail closed if an old advice class invokes this method directly. */
    public static void recordPacket(String direction, String protocol, int packetId,
                                    String packetName, String state, byte[] data) {
        throw new IllegalStateException(DISABLED);
    }
}
