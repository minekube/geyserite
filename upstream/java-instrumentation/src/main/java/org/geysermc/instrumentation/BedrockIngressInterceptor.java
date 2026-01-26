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

            // Get packet info from codec
            String packetName = packet.getClass().getSimpleName();
            int packetId = getPacketId(handler, packet);

            // Serialize packet using codec (same as BedrockPacketInterceptor)
            byte[] rawBytes = serializePacket(handler, packet);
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
            // Try to get session from handler (may be in superclass)
            Object geyserSession = getFieldFromHierarchy(handler, "session");
            if (geyserSession != null) {
                Method method = geyserSession.getClass().getMethod("javaUuid");
                Object uuid = method.invoke(geyserSession);
                return "java_session_" + uuid.toString().replace("-", "");
            }
        } catch (Exception e) {}
        return "java_session_unknown";
    }

    /**
     * Get packet ID from the BedrockCodec via the handler's session.
     * Navigation: handler.session -> getUpstream() -> getSession() -> getCodec() -> getPacketDefinition(class).getId()
     */
    @SuppressWarnings("unchecked")
    private static int getPacketId(Object handler, Object packet) {
        try {
            // Get GeyserSession from handler (may be in superclass)
            Object geyserSession = getFieldFromHierarchy(handler, "session");
            if (geyserSession != null) {
                // Get UpstreamSession: geyserSession.getUpstream()
                Object upstreamSession = callMethod(geyserSession, "getUpstream");
                if (upstreamSession != null) {
                    // Get BedrockServerSession: upstreamSession.getSession()
                    Object bedrockServerSession = callMethod(upstreamSession, "getSession");
                    if (bedrockServerSession != null) {
                        // Get codec from BedrockServerSession
                        Object codec = callMethod(bedrockServerSession, "getCodec");
                        if (codec != null) {
                            // Get packet definition: codec.getPacketDefinition(packet.getClass())
                            Class<?> packetClass = packet.getClass();
                            for (Method m : codec.getClass().getMethods()) {
                                if (m.getName().equals("getPacketDefinition") && m.getParameterCount() == 1
                                        && m.getParameterTypes()[0] == Class.class) {
                                    Object definition = m.invoke(codec, packetClass);
                                    if (definition != null) {
                                        // Get ID: definition.getId()
                                        Method getId = definition.getClass().getMethod("getId");
                                        return (int) getId.invoke(definition);
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        } catch (Exception e) {
            // Fall through to fallback
        }
        // Fallback: use class name hash (should rarely happen)
        return packet.getClass().getSimpleName().hashCode() & 0xFFFF;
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
     * Serialize packet to raw bytes using the session's codec.
     * Navigation: handler.session -> getUpstream() -> getSession() -> getCodec(), getPeer().getCodecHelper()
     */
    private static byte[] serializePacket(Object handler, Object packet) {
        String packetName = packet.getClass().getSimpleName();

        try {
            // Get GeyserSession from handler (may be in superclass)
            Object geyserSession = getFieldFromHierarchy(handler, "session");
            if (geyserSession == null) {
                System.err.println("[PacketCapture] C→P " + packetName + ": geyserSession is null");
                return fallbackSerialize(packet, packetName);
            }

            // Get UpstreamSession: geyserSession.getUpstream()
            Object upstreamSession = callMethod(geyserSession, "getUpstream");
            if (upstreamSession == null) {
                System.err.println("[PacketCapture] C→P " + packetName + ": upstreamSession is null");
                return fallbackSerialize(packet, packetName);
            }

            // Get BedrockServerSession: upstreamSession.getSession()
            Object bedrockServerSession = callMethod(upstreamSession, "getSession");
            if (bedrockServerSession == null) {
                System.err.println("[PacketCapture] C→P " + packetName + ": bedrockServerSession is null");
                return fallbackSerialize(packet, packetName);
            }

            // Get codec from BedrockServerSession
            Object codec = callMethod(bedrockServerSession, "getCodec");
            if (codec == null) {
                System.err.println("[PacketCapture] C→P " + packetName + ": codec is null");
                return fallbackSerialize(packet, packetName);
            }

            // Get codec helper from peer
            Object peer = callMethod(bedrockServerSession, "getPeer");
            if (peer == null) {
                System.err.println("[PacketCapture] C→P " + packetName + ": peer is null");
                return fallbackSerialize(packet, packetName);
            }

            Object helper = callMethod(peer, "getCodecHelper");
            if (helper == null) {
                System.err.println("[PacketCapture] C→P " + packetName + ": helper is null");
                return fallbackSerialize(packet, packetName);
            }

            // Create a ByteBuf to serialize into
            Class<?> unpooledClass = Class.forName("io.netty.buffer.Unpooled");
            java.lang.reflect.Method bufferMethod = unpooledClass.getMethod("buffer", int.class);
            Object byteBuf = bufferMethod.invoke(null, 4096);

            try {
                // Try to serialize using codec.tryEncode(helper, buf, packet)
                boolean encoded = false;
                Exception lastError = null;
                for (java.lang.reflect.Method method : codec.getClass().getMethods()) {
                    if (method.getName().equals("tryEncode") && method.getParameterCount() == 3) {
                        try {
                            method.invoke(codec, helper, byteBuf, packet);
                            encoded = true;
                            break;
                        } catch (Exception e) {
                            lastError = e;
                            // Try next method signature
                        }
                    }
                }

                if (!encoded && lastError != null) {
                    System.err.println("[PacketCapture] C→P " + packetName + ": tryEncode failed: " + lastError.getMessage());
                }

                // Read bytes from ByteBuf
                java.lang.reflect.Method readableBytes = byteBuf.getClass().getMethod("readableBytes");
                int length = (int) readableBytes.invoke(byteBuf);

                if (length > 0) {
                    byte[] bytes = new byte[length];
                    java.lang.reflect.Method getBytes = byteBuf.getClass().getMethod("getBytes", int.class, byte[].class);
                    getBytes.invoke(byteBuf, 0, bytes);
                    return bytes;
                } else {
                    System.err.println("[PacketCapture] C→P " + packetName + ": tryEncode produced 0 bytes");
                }
            } finally {
                // Release ByteBuf
                java.lang.reflect.Method release = byteBuf.getClass().getMethod("release");
                release.invoke(byteBuf);
            }
        } catch (Exception e) {
            System.err.println("[PacketCapture] C→P " + packetName + ": exception: " + e.getMessage());
        }

        return fallbackSerialize(packet, packetName);
    }

    /**
     * Fallback serialization using packet's toString()
     */
    private static byte[] fallbackSerialize(Object packet, String packetName) {
        System.err.println("[PacketCapture] WARNING: Using toString() fallback for C→P " + packetName + " - replay will NOT work");
        try {
            String str = packet.toString();
            return str.getBytes(java.nio.charset.StandardCharsets.UTF_8);
        } catch (Exception e) {
            return new byte[0];
        }
    }

    /**
     * Get a field from an object, searching the entire class hierarchy.
     * This is needed because 'session' field is in LoggingPacketHandler (superclass of UpstreamPacketHandler).
     */
    private static Object getFieldFromHierarchy(Object obj, String fieldName) {
        Class<?> clazz = obj.getClass();
        while (clazz != null) {
            try {
                var field = clazz.getDeclaredField(fieldName);
                field.setAccessible(true);
                return field.get(obj);
            } catch (NoSuchFieldException e) {
                // Try superclass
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
