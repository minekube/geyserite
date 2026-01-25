package org.geysermc.instrumentation;

import net.bytebuddy.implementation.bind.annotation.Argument;
import net.bytebuddy.implementation.bind.annotation.RuntimeType;
import net.bytebuddy.implementation.bind.annotation.SuperCall;
import net.bytebuddy.implementation.bind.annotation.This;

import java.util.concurrent.Callable;

/**
 * Intercepts GeyserSession.sendUpstreamPacket() - Proxy→Client Bedrock packets
 */
public class BedrockPacketInterceptor {

    @RuntimeType
    public static void intercept(
        @This Object session,
        @Argument(0) Object packet,
        @SuperCall Callable<?> zuper
    ) throws Exception {
        try {
            // Get session ID
            String sessionId = getSessionId(session);

            // Get packet info
            String packetName = packet.getClass().getSimpleName();
            int packetId = getPacketId(packet);
            int size = getPacketSize(packet);
            String state = getSessionState(session);

            // Direction: Proxy→Client (sending TO Bedrock client)
            String direction = "P→C";

            // Create packet entry
            PacketEntry entry = new PacketEntry(
                PacketCaptureWriter.getTimestamp(),
                direction,
                "Bedrock",
                packetId,
                packetName,
                state,
                size
            );

            // Capture it
            PacketCaptureWriter.capturePacket(sessionId, entry);
            System.out.println("[PacketCapture] Captured P→C Bedrock: " + packetName);

        } catch (Exception e) {
            // Don't break packet processing if capture fails
            System.err.println("[PacketCapture] Error capturing Bedrock packet: " + e.getMessage());
            e.printStackTrace();
        }

        // Call original method
        zuper.call();
    }

    private static String getSessionId(Object session) {
        try {
            // Try to get session ID via reflection
            var method = session.getClass().getMethod("javaUuid");
            Object uuid = method.invoke(session);
            return "java_session_" + uuid.toString().replace("-", "");
        } catch (Exception e) {
            return "java_session_unknown";
        }
    }

    private static int getPacketId(Object packet) {
        try {
            // Try to get packet ID from packet
            var field = packet.getClass().getField("PACKET_ID");
            return (int) field.get(null);
        } catch (Exception e) {
            // Fallback: hash of class name
            return packet.getClass().getSimpleName().hashCode() & 0xFFFF;
        }
    }

    private static int getPacketSize(Object packet) {
        // Approximate size - would need actual serialization
        return 0; // Placeholder
    }

    private static String getSessionState(Object session) {
        try {
            // Try to get connection state
            var method = session.getClass().getMethod("getConnectionState");
            Object state = method.invoke(session);
            return state.toString();
        } catch (Exception e) {
            return "Unknown";
        }
    }
}
