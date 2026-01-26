package dev.geyserite.agent;

import net.bytebuddy.asm.Advice;

/**
 * Intercepts Bedrock packets received FROM the Bedrock client BY Geyser (C→P)
 */
public class BedrockIngressAdvice {

    @Advice.OnMethodEnter
    public static void onHandlePacket(@Advice.Argument(0) Object packet) {
        try {
            if (packet == null) return;

            Class<?> packetClass = packet.getClass();
            String packetName = packetClass.getSimpleName();

            // Get packet ID
            int packetId = getPacketId(packet);

            // Serialize packet
            byte[] data = serializePacket(packet);

            PacketCaptureAgent.recordPacket(
                "C→P",      // Direction: Client to Proxy
                "Bedrock",  // Protocol
                packetId,
                packetName,
                "InGame",
                data
            );
        } catch (Exception e) {
            // Silently ignore
        }
    }

    private static int getPacketId(Object packet) {
        try {
            java.lang.reflect.Method getPacketId = packet.getClass().getMethod("getPacketId");
            return (int) getPacketId.invoke(packet);
        } catch (Exception e) {
            return -1;
        }
    }

    private static byte[] serializePacket(Object packet) {
        try {
            return packet.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8);
        } catch (Exception e) {
            return null;
        }
    }
}
