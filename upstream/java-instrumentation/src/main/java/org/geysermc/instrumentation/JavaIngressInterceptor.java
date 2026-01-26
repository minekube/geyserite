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

    // Cached reflection handles for performance
    private static volatile Method unpooledBufferMethod;
    private static volatile boolean initAttempted = false;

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

            // Serialize packet using MCProtocolLib's serialize method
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
            System.err.println("[PacketCapture] Error in JavaIngress: " + e.getMessage());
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

    /**
     * Serialize a packet to raw bytes using MCProtocolLib's serialize(ByteBuf) method.
     */
    private static byte[] serializePacket(Object packet) {
        try {
            // Initialize reflection handles once
            if (!initAttempted) {
                synchronized (JavaIngressInterceptor.class) {
                    if (!initAttempted) {
                        initReflection();
                        initAttempted = true;
                    }
                }
            }

            if (unpooledBufferMethod == null) {
                return fallbackSerialize(packet);
            }

            // Create a ByteBuf: Unpooled.buffer()
            Object byteBuf = unpooledBufferMethod.invoke(null);

            try {
                // Find and call packet.serialize(byteBuf)
                Method serialize = findSerializeMethod(packet);
                if (serialize != null) {
                    serialize.invoke(packet, byteBuf);
                } else {
                    return fallbackSerialize(packet);
                }

                // Get readable bytes count
                Method readableBytes = byteBuf.getClass().getMethod("readableBytes");
                int length = (int) readableBytes.invoke(byteBuf);

                if (length == 0) {
                    return new byte[0];
                }

                // Read all bytes
                byte[] result = new byte[length];
                Method readBytesMethod = byteBuf.getClass().getMethod("readBytes", byte[].class);
                readBytesMethod.invoke(byteBuf, result);

                return result;
            } finally {
                // Release the ByteBuf
                try {
                    Method release = byteBuf.getClass().getMethod("release");
                    release.invoke(byteBuf);
                } catch (Exception e) {}
            }
        } catch (Exception e) {
            return fallbackSerialize(packet);
        }
    }

    private static void initReflection() {
        try {
            Class<?> unpooledClass = Class.forName("io.netty.buffer.Unpooled");
            unpooledBufferMethod = unpooledClass.getMethod("buffer");
        } catch (Exception e) {
            System.err.println("[PacketCapture] Failed to init Netty reflection (ingress): " + e.getMessage());
        }
    }

    /**
     * Find the serialize(ByteBuf) method on the packet
     */
    private static Method findSerializeMethod(Object packet) {
        try {
            for (Method m : packet.getClass().getMethods()) {
                if (m.getName().equals("serialize") && m.getParameterCount() == 1) {
                    Class<?> paramType = m.getParameterTypes()[0];
                    if (paramType.getName().contains("ByteBuf")) {
                        m.setAccessible(true);
                        return m;
                    }
                }
            }
        } catch (Exception e) {}
        return null;
    }

    private static byte[] fallbackSerialize(Object packet) {
        try {
            String str = packet.toString();
            System.err.println("[PacketCapture] WARNING: toString() fallback for S→P " +
                packet.getClass().getSimpleName());
            return str.getBytes(java.nio.charset.StandardCharsets.UTF_8);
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
