package org.geysermc.instrumentation;

import net.bytebuddy.implementation.bind.annotation.Argument;
import net.bytebuddy.implementation.bind.annotation.RuntimeType;
import net.bytebuddy.implementation.bind.annotation.SuperCall;
import net.bytebuddy.implementation.bind.annotation.This;

import java.lang.reflect.Method;
import java.nio.ByteBuffer;
import java.util.concurrent.Callable;

/**
 * Intercepts BedrockServerSession.sendPacket() - Proxy→Client Bedrock packets
 *
 * This hooks the low-level CloudburstMC method that ALL Bedrock packets go through,
 * ensuring we capture everything including StartGamePacket, BiomeDefinitionListPacket, etc.
 */
public class BedrockPacketInterceptor {

    @RuntimeType
    public static void intercept(
        @This Object bedrockSession,
        @Argument(0) Object packet,
        @SuperCall Callable<?> zuper
    ) throws Exception {
        try {
            // Get session ID from BedrockServerSession
            String sessionId = getSessionId(bedrockSession);

            // Get packet info from codec
            String packetName = packet.getClass().getSimpleName();
            int packetId = getPacketId(bedrockSession, packet);

            // Try to serialize packet to bytes
            byte[] rawBytes = serializePacket(bedrockSession, packet);
            int size = rawBytes != null ? rawBytes.length : 0;

            // Direction: Proxy→Client (sending TO Bedrock client)
            String direction = "P→C";

            // Create packet entry with raw bytes
            PacketEntry entry = new PacketEntry(
                PacketCaptureWriter.getTimestamp(),
                direction,
                "Bedrock",
                packetId,
                packetName,
                "InGame", // State not easily available at this level
                size,
                rawBytes
            );

            // Capture it
            PacketCaptureWriter.capturePacket(sessionId, entry);

        } catch (Exception e) {
            // Don't break packet processing if capture fails
            System.err.println("[PacketCapture] Error capturing Bedrock packet: " + e.getMessage());
        }

        // Call original method
        zuper.call();
    }

    private static String getSessionId(Object bedrockSession) {
        try {
            // Try to get peer address as session identifier
            Object peer = callMethod(bedrockSession, "getPeer");
            if (peer != null) {
                Object channel = callMethod(peer, "getChannel");
                if (channel != null) {
                    Object remoteAddress = callMethod(channel, "remoteAddress");
                    if (remoteAddress != null) {
                        return "bedrock_session_" + remoteAddress.toString().hashCode();
                    }
                }
            }
        } catch (Exception e) {}
        return "bedrock_session_unknown";
    }

    /**
     * Get packet ID from the BedrockCodec via BedrockServerSession.
     * Uses codec.getPacketDefinition(packetClass).getId() - the same method
     * the codec itself uses for serialization.
     */
    @SuppressWarnings("unchecked")
    private static int getPacketId(Object bedrockSession, Object packet) {
        try {
            // Get codec from session: bedrockSession.getCodec()
            Object codec = callMethod(bedrockSession, "getCodec");
            if (codec != null) {
                // Get packet definition: codec.getPacketDefinition(packet.getClass())
                Class<?> packetClass = packet.getClass();
                Method getPacketDefinition = null;
                for (Method m : codec.getClass().getMethods()) {
                    if (m.getName().equals("getPacketDefinition") && m.getParameterCount() == 1
                            && m.getParameterTypes()[0] == Class.class) {
                        getPacketDefinition = m;
                        break;
                    }
                }
                if (getPacketDefinition != null) {
                    Object definition = getPacketDefinition.invoke(codec, packetClass);
                    if (definition != null) {
                        // Get ID from definition: definition.getId()
                        Method getId = definition.getClass().getMethod("getId");
                        return (int) getId.invoke(definition);
                    }
                }
            }
        } catch (Exception e) {
            // Fall through to fallback
        }
        // Fallback: use class name hash (should rarely happen)
        return packet.getClass().getSimpleName().hashCode() & 0xFFFF;
    }

    /**
     * Serialize packet to raw bytes using the session's codec
     */
    private static byte[] serializePacket(Object bedrockSession, Object packet) {
        try {
            // Get the codec directly from BedrockServerSession
            Object codec = callMethod(bedrockSession, "getCodec");
            if (codec == null) {
                return fallbackSerialize(packet);
            }

            // Get codec helper from peer
            Object peer = callMethod(bedrockSession, "getPeer");
            if (peer == null) {
                return fallbackSerialize(packet);
            }

            Object helper = callMethod(peer, "getCodecHelper");
            if (helper == null) {
                return fallbackSerialize(packet);
            }

            // Create a ByteBuf to serialize into
            Class<?> unpooledClass = Class.forName("io.netty.buffer.Unpooled");
            Method bufferMethod = unpooledClass.getMethod("buffer", int.class);
            Object byteBuf = bufferMethod.invoke(null, 4096);

            try {
                // Try to serialize using codec.tryEncode(helper, buf, packet)
                // Find the tryEncode method by iterating over all methods
                for (Method method : codec.getClass().getMethods()) {
                    if (method.getName().equals("tryEncode") && method.getParameterCount() == 3) {
                        try {
                            method.invoke(codec, helper, byteBuf, packet);
                            break;
                        } catch (Exception e) {
                            // Try next method signature
                        }
                    }
                }

                // Read bytes from ByteBuf
                Method readableBytes = byteBuf.getClass().getMethod("readableBytes");
                int length = (int) readableBytes.invoke(byteBuf);

                if (length > 0) {
                    byte[] bytes = new byte[length];
                    Method getBytes = byteBuf.getClass().getMethod("getBytes", int.class, byte[].class);
                    getBytes.invoke(byteBuf, 0, bytes);
                    return bytes;
                }
            } finally {
                // Release ByteBuf
                Method release = byteBuf.getClass().getMethod("release");
                release.invoke(byteBuf);
            }
        } catch (Exception e) {
            // Fall through to fallback
        }

        return fallbackSerialize(packet);
    }

    /**
     * Fallback serialization using packet's toString()
     */
    private static byte[] fallbackSerialize(Object packet) {
        try {
            String str = packet.toString();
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
            // Try getter method
            return callMethod(obj, "get" + Character.toUpperCase(fieldName.charAt(0)) + fieldName.substring(1));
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

    private static String getSessionState(Object session) {
        try {
            var method = session.getClass().getMethod("getConnectionState");
            Object state = method.invoke(session);
            return state != null ? state.toString() : "Unknown";
        } catch (Exception e) {
            return "Unknown";
        }
    }
}
