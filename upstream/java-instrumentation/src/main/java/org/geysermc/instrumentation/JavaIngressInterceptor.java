package org.geysermc.instrumentation;

import net.bytebuddy.implementation.bind.annotation.Argument;
import net.bytebuddy.implementation.bind.annotation.RuntimeType;
import net.bytebuddy.implementation.bind.annotation.SuperCall;
import net.bytebuddy.implementation.bind.annotation.This;

import java.lang.reflect.Method;
import java.util.concurrent.Callable;

/**
 * Intercepts incoming Java packets from server (S→P direction)
 * Hooks GeyserSessionAdapter.packetReceived(Session session, Packet packet)
 */
public class JavaIngressInterceptor {

    @RuntimeType
    public static void intercept(
        @This Object adapter,
        @Argument(0) Object mcSession,
        @Argument(1) Object packet,
        @SuperCall Callable<?> zuper
    ) throws Exception {
        try {
            // Get session ID from adapter's geyserSession field
            String sessionId = getSessionId(adapter);

            // Get packet info
            String packetName = packet.getClass().getSimpleName();
            int packetId = getPacketId(packet);

            // Serialize packet
            byte[] rawBytes = serializePacket(packet);
            int size = rawBytes != null ? rawBytes.length : 0;

            // Direction: Server→Proxy (incoming FROM Java server)
            String direction = "S→P";

            // Create packet entry
            PacketEntry entry = new PacketEntry(
                PacketCaptureWriter.getTimestamp(),
                direction,
                "Java",
                packetId,
                packetName,
                "Play",
                size,
                rawBytes
            );

            // Capture it
            PacketCaptureWriter.capturePacket(sessionId, entry);

        } catch (Exception e) {
            // Don't break packet processing
        }

        // Call original method
        zuper.call();
    }

    private static String getSessionId(Object adapter) {
        try {
            // GeyserSessionAdapter has a geyserSession field
            Object geyserSession = getField(adapter, "geyserSession");
            if (geyserSession != null) {
                Method method = geyserSession.getClass().getMethod("javaUuid");
                Object uuid = method.invoke(geyserSession);
                return "java_session_" + uuid.toString().replace("-", "");
            }
        } catch (Exception e) {}
        return "java_session_unknown";
    }

    private static int getPacketId(Object packet) {
        try {
            Method method = packet.getClass().getMethod("getId");
            return (int) method.invoke(packet);
        } catch (Exception e) {
            return packet.getClass().getSimpleName().hashCode() & 0xFFFF;
        }
    }

    private static byte[] serializePacket(Object packet) {
        try {
            return packet.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8);
        } catch (Exception e) {
            return new byte[0];
        }
    }

    private static Object getField(Object obj, String fieldName) {
        try {
            var field = obj.getClass().getDeclaredField(fieldName);
            field.setAccessible(true);
            return field.get(obj);
        } catch (Exception e) {
            try {
                Method method = obj.getClass().getMethod("get" + Character.toUpperCase(fieldName.charAt(0)) + fieldName.substring(1));
                return method.invoke(obj);
            } catch (Exception e2) {
                return null;
            }
        }
    }
}
