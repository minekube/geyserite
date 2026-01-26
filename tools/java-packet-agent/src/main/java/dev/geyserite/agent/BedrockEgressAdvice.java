package dev.geyserite.agent;

import net.bytebuddy.asm.Advice;

/**
 * Intercepts Bedrock packets being sent FROM Geyser TO the Bedrock client (P→C)
 */
public class BedrockEgressAdvice {

    @Advice.OnMethodEnter
    public static void onSendUpstreamPacket(@Advice.Argument(0) Object packet) {
        try {
            if (packet == null) return;

            Class<?> packetClass = packet.getClass();
            String packetName = packetClass.getSimpleName();

            // Get packet ID via reflection
            int packetId = getPacketId(packet);

            // Serialize packet to bytes
            byte[] data = serializePacket(packet);

            PacketCaptureAgent.recordPacket(
                "P→C",      // Direction: Proxy to Client
                "Bedrock",  // Protocol
                packetId,
                packetName,
                "InGame",   // State (simplified)
                data
            );
        } catch (Exception e) {
            // Silently ignore to not break Geyser
        }
    }

    private static int getPacketId(Object packet) {
        try {
            // Try to get packet ID from BedrockPacket interface
            java.lang.reflect.Method getPacketId = packet.getClass().getMethod("getPacketId");
            return (int) getPacketId.invoke(packet);
        } catch (Exception e) {
            return -1;
        }
    }

    private static byte[] serializePacket(Object packet) {
        try {
            // Try to use CloudburstMC codec to serialize
            // This is a simplified approach - full implementation would use the actual codec
            java.lang.reflect.Method toByteArray = findMethod(packet.getClass(), "toByteArray", "serialize", "encode");
            if (toByteArray != null) {
                return (byte[]) toByteArray.invoke(packet);
            }

            // Fallback: convert to string representation
            return packet.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8);
        } catch (Exception e) {
            return null;
        }
    }

    private static java.lang.reflect.Method findMethod(Class<?> clazz, String... names) {
        for (String name : names) {
            try {
                return clazz.getMethod(name);
            } catch (NoSuchMethodException ignored) {}
        }
        return null;
    }
}
