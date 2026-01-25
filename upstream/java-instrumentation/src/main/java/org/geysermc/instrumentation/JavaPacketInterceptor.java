package org.geysermc.instrumentation;

import net.bytebuddy.implementation.bind.annotation.Argument;
import net.bytebuddy.implementation.bind.annotation.RuntimeType;
import net.bytebuddy.implementation.bind.annotation.SuperCall;
import net.bytebuddy.implementation.bind.annotation.This;

import java.util.concurrent.Callable;

/**
 * Intercepts GeyserSession.sendDownstreamGamePacket() - Proxy→Server Java packets
 */
public class JavaPacketInterceptor {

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
            String state = getProtocolState(session);

            // Direction: Proxy→Server (sending TO Java server)
            String direction = "P→S";

            // Create packet entry
            PacketEntry entry = new PacketEntry(
                PacketCaptureWriter.getTimestamp(),
                direction,
                "Java",
                packetId,
                packetName,
                state,
                size
            );

            // Capture it
            PacketCaptureWriter.capturePacket(sessionId, entry);
            System.out.println("[PacketCapture] Captured P→S Java: " + packetName);

        } catch (Exception e) {
            // Don't break packet processing if capture fails
            System.err.println("[PacketCapture] Error capturing Java packet: " + e.getMessage());
            e.printStackTrace();
        }

        // Call original method
        zuper.call();
    }

    private static String getSessionId(Object session) {
        try {
            var method = session.getClass().getMethod("javaUuid");
            Object uuid = method.invoke(session);
            return "java_session_" + uuid.toString().replace("-", "");
        } catch (Exception e) {
            return "java_session_unknown";
        }
    }

    private static int getPacketId(Object packet) {
        try {
            // Try to get packet ID
            var method = packet.getClass().getMethod("getId");
            return (int) method.invoke(packet);
        } catch (Exception e) {
            return packet.getClass().getSimpleName().hashCode() & 0xFFFF;
        }
    }

    private static int getPacketSize(Object packet) {
        // Approximate size
        return 0; // Placeholder
    }

    private static String getProtocolState(Object session) {
        try {
            var method = session.getClass().getMethod("getProtocolState");
            Object state = method.invoke(session);
            return state.toString();
        } catch (Exception e) {
            return "Unknown";
        }
    }
}
