package org.geysermc.instrumentation;

import net.bytebuddy.implementation.bind.annotation.Argument;
import net.bytebuddy.implementation.bind.annotation.RuntimeType;
import net.bytebuddy.implementation.bind.annotation.SuperCall;
import net.bytebuddy.implementation.bind.annotation.This;

import java.lang.reflect.Method;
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
            String state = getProtocolState(session);

            // Serialize packet to bytes
            byte[] rawBytes = serializePacket(packet);
            int size = rawBytes != null ? rawBytes.length : 0;

            // Direction: Proxy→Server (sending TO Java server)
            String direction = "P→S";

            // Create packet entry with raw bytes
            PacketEntry entry = new PacketEntry(
                PacketCaptureWriter.getTimestamp(),
                direction,
                "Java",
                packetId,
                packetName,
                state,
                size,
                rawBytes
            );

            // Capture it
            PacketCaptureWriter.capturePacket(sessionId, entry);

        } catch (Exception e) {
            System.err.println("[PacketCapture] Error capturing Java packet: " + e.getMessage());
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
            var method = packet.getClass().getMethod("getId");
            return (int) method.invoke(packet);
        } catch (Exception e) {
            return packet.getClass().getSimpleName().hashCode() & 0xFFFF;
        }
    }

    private static byte[] serializePacket(Object packet) {
        // Use toString() as fallback - it contains the packet data fields
        try {
            String str = packet.toString();
            return str.getBytes(java.nio.charset.StandardCharsets.UTF_8);
        } catch (Exception e) {
            return new byte[0];
        }
    }

    private static String getProtocolState(Object session) {
        try {
            var method = session.getClass().getMethod("getProtocolState");
            Object state = method.invoke(session);
            return state != null ? state.toString() : "Unknown";
        } catch (Exception e) {
            return "Unknown";
        }
    }
}
