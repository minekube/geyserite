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

    // Cached reflection handle for Unpooled.buffer()
    private static volatile Method unpooledBufferMethod;
    private static volatile boolean initAttempted = false;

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
            int packetId = getPacketId(session, packet);
            String state = getProtocolState(session);

            // Serialize packet to bytes using MCProtocolLib's codec-based serialization
            byte[] rawBytes = serializePacket(session, packet);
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

    private static int getPacketId(Object session, Object packet) {
        try {
            // Get protocol from session
            Object protocol = getFieldFromHierarchy(session, "protocol");
            if (protocol != null) {
                // Get PacketRegistry from protocol
                Object registry = callMethod(protocol, "getOutboundPacketRegistry");
                if (registry != null) {
                    // Get packet ID from registry
                    Method getIdMethod = findMethodByName(registry.getClass(), "getServerboundId", Class.class);
                    if (getIdMethod != null) {
                        return (int) getIdMethod.invoke(registry, packet.getClass());
                    }
                }
            }
        } catch (Exception e) {
            // Fallback
        }
        // Fallback: use class name hash
        return packet.getClass().getSimpleName().hashCode() & 0xFFFF;
    }

    /**
     * Serialize a packet to raw bytes using MCProtocolLib's codec-based serialization.
     * Navigation: session → protocol → getOutboundPacketRegistry() → PacketRegistry → serialize
     */
    private static byte[] serializePacket(Object session, Object packet) {
        String packetName = packet.getClass().getSimpleName();
        try {
            // Initialize Unpooled.buffer() once
            if (!initAttempted) {
                synchronized (JavaPacketInterceptor.class) {
                    if (!initAttempted) {
                        initReflection(packet);
                        initAttempted = true;
                    }
                }
            }

            if (unpooledBufferMethod == null) {
                System.err.println("[PacketCapture] P→S " + packetName + ": Unpooled not initialized");
                return fallbackSerialize(packet, packetName);
            }

            // Get protocol from session: session.protocol (private field)
            Object protocol = getFieldFromHierarchy(session, "protocol");
            if (protocol == null) {
                System.err.println("[PacketCapture] P→S " + packetName + ": protocol is null");
                return fallbackSerialize(packet, packetName);
            }

            // Get PacketRegistry from protocol: protocol.getOutboundPacketRegistry()
            Object registry = callMethod(protocol, "getOutboundPacketRegistry");
            if (registry == null) {
                System.err.println("[PacketCapture] P→S " + packetName + ": registry is null");
                return fallbackSerialize(packet, packetName);
            }

            // Get packet ID: registry.getServerboundId(packet.getClass())
            int packetId;
            try {
                Method getIdMethod = findMethodByName(registry.getClass(), "getServerboundId", Class.class);
                if (getIdMethod == null) {
                    System.err.println("[PacketCapture] P→S " + packetName + ": getServerboundId method not found");
                    return fallbackSerialize(packet, packetName);
                }
                packetId = (int) getIdMethod.invoke(registry, packet.getClass());
            } catch (Exception e) {
                System.err.println("[PacketCapture] P→S " + packetName + ": getServerboundId failed: " + e.getMessage());
                return fallbackSerialize(packet, packetName);
            }

            // Get PacketDefinition: registry.getServerboundDefinition(packetId)
            Object definition;
            try {
                Method getDefMethod = findMethodByName(registry.getClass(), "getServerboundDefinition", int.class);
                if (getDefMethod == null) {
                    System.err.println("[PacketCapture] P→S " + packetName + ": getServerboundDefinition method not found");
                    return fallbackSerialize(packet, packetName);
                }
                definition = getDefMethod.invoke(registry, packetId);
            } catch (Exception e) {
                System.err.println("[PacketCapture] P→S " + packetName + ": getServerboundDefinition failed: " + e.getMessage());
                return fallbackSerialize(packet, packetName);
            }

            // Get serializer: definition.getSerializer()
            Object serializer = callMethod(definition, "getSerializer");
            if (serializer == null) {
                System.err.println("[PacketCapture] P→S " + packetName + ": serializer is null");
                return fallbackSerialize(packet, packetName);
            }

            // Create ByteBuf
            Object byteBuf = unpooledBufferMethod.invoke(null);

            try {
                // Call serializer.serialize(byteBuf, packet)
                Method serializeMethod = findMethodByName(serializer.getClass(), "serialize", null, null);
                if (serializeMethod == null) {
                    // Find serialize method with 2 params
                    for (Method m : serializer.getClass().getMethods()) {
                        if (m.getName().equals("serialize") && m.getParameterCount() == 2) {
                            serializeMethod = m;
                            break;
                        }
                    }
                }
                if (serializeMethod != null) {
                    serializeMethod.invoke(serializer, byteBuf, packet);
                } else {
                    System.err.println("[PacketCapture] P→S " + packetName + ": serialize method not found");
                    return fallbackSerialize(packet, packetName);
                }

                // Read bytes from ByteBuf
                Method readableBytes = byteBuf.getClass().getMethod("readableBytes");
                int length = (int) readableBytes.invoke(byteBuf);

                if (length > 0) {
                    byte[] result = new byte[length];
                    Method readBytesMethod = byteBuf.getClass().getMethod("readBytes", byte[].class);
                    readBytesMethod.invoke(byteBuf, result);
                    return result;
                } else {
                    System.err.println("[PacketCapture] P→S " + packetName + ": serialize produced 0 bytes");
                }
            } finally {
                // Release ByteBuf
                try {
                    Method release = byteBuf.getClass().getMethod("release");
                    release.invoke(byteBuf);
                } catch (Exception e) {
                    // Ignore
                }
            }
        } catch (Exception e) {
            System.err.println("[PacketCapture] P→S " + packetName + ": exception: " + e.getMessage());
        }

        return fallbackSerialize(packet, packetName);
    }

    private static void initReflection(Object packet) {
        try {
            // Find Unpooled class from Netty
            Class<?> unpooledClass = Class.forName("io.netty.buffer.Unpooled");
            unpooledBufferMethod = unpooledClass.getMethod("buffer");

            System.out.println("[PacketCapture] Netty reflection initialized successfully");
        } catch (Exception e) {
            System.err.println("[PacketCapture] Failed to init Netty reflection: " + e.getMessage());
        }
    }

    private static byte[] fallbackSerialize(Object packet, String packetName) {
        // Fallback to toString() - not ideal for replay but better than nothing
        System.err.println("[PacketCapture] WARNING: Using toString() fallback for P→S " +
            packetName + " - replay will NOT work for this packet");
        try {
            String str = packet.toString();
            return str.getBytes(java.nio.charset.StandardCharsets.UTF_8);
        } catch (Exception e) {
            return new byte[0];
        }
    }

    /**
     * Get a field from an object, searching the entire class hierarchy.
     */
    private static Object getFieldFromHierarchy(Object obj, String fieldName) {
        Class<?> clazz = obj.getClass();
        while (clazz != null) {
            try {
                var field = clazz.getDeclaredField(fieldName);
                field.setAccessible(true);
                return field.get(obj);
            } catch (NoSuchFieldException e) {
                clazz = clazz.getSuperclass();
            } catch (Exception e) {
                break;
            }
        }
        // Fallback: try getter method
        try {
            Method method = obj.getClass().getMethod("get" + Character.toUpperCase(fieldName.charAt(0)) + fieldName.substring(1));
            return method.invoke(obj);
        } catch (Exception e) {
            return null;
        }
    }

    private static Object callMethod(Object obj, String methodName) {
        try {
            Method method = obj.getClass().getMethod(methodName);
            return method.invoke(obj);
        } catch (Exception e) {
            return null;
        }
    }

    /**
     * Find a method by name with optional parameter types (null means any type).
     */
    private static Method findMethodByName(Class<?> clazz, String methodName, Class<?>... paramTypes) {
        for (Method m : clazz.getMethods()) {
            if (!m.getName().equals(methodName)) continue;
            if (paramTypes != null && paramTypes.length > 0) {
                if (m.getParameterCount() != paramTypes.length) continue;
                boolean match = true;
                for (int i = 0; i < paramTypes.length; i++) {
                    if (paramTypes[i] != null && !paramTypes[i].equals(m.getParameterTypes()[i])) {
                        match = false;
                        break;
                    }
                }
                if (!match) continue;
            }
            return m;
        }
        return null;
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
