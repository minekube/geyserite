package org.geysermc.instrumentation;

import net.bytebuddy.implementation.bind.annotation.Argument;
import net.bytebuddy.implementation.bind.annotation.RuntimeType;
import net.bytebuddy.implementation.bind.annotation.SuperCall;
import net.bytebuddy.implementation.bind.annotation.This;

import java.lang.reflect.Method;
import java.util.concurrent.Callable;

/**
 * Intercepts incoming Bedrock packets from client (C→P direction)
 */
public class BedrockIngressInterceptor {

    @RuntimeType
    public static Object intercept(
        @This Object handler,
        @Argument(0) Object packet,
        @SuperCall Callable<?> zuper
    ) throws Exception {
        try {
            // Get session from handler
            String sessionId = getSessionId(handler);

            // Get packet info
            String packetName = packet.getClass().getSimpleName();
            int packetId = getPacketId(packet);

            // Serialize packet
            byte[] rawBytes = serializePacket(packet);
            int size = rawBytes != null ? rawBytes.length : 0;

            // Direction: Client→Proxy (incoming FROM Bedrock client)
            String direction = "C→P";

            // Create packet entry
            PacketEntry entry = new PacketEntry(
                PacketCaptureWriter.getTimestamp(),
                direction,
                "Bedrock",
                packetId,
                packetName,
                "InGame",
                size,
                rawBytes
            );

            // Capture it
            PacketCaptureWriter.capturePacket(sessionId, entry);

        } catch (Exception e) {
            // Don't break packet processing
        }

        // Call original method
        return zuper.call();
    }

    private static String getSessionId(Object handler) {
        try {
            // Try to get session from handler
            Object session = getField(handler, "session");
            if (session != null) {
                Method method = session.getClass().getMethod("javaUuid");
                Object uuid = method.invoke(session);
                return "java_session_" + uuid.toString().replace("-", "");
            }
        } catch (Exception e) {}
        return "java_session_unknown";
    }

    private static int getPacketId(Object packet) {
        try {
            Method method = packet.getClass().getMethod("getPacketId");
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
