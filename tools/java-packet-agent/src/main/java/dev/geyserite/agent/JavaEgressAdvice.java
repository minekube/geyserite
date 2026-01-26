package dev.geyserite.agent;

import net.bytebuddy.asm.Advice;

/**
 * Intercepts Java packets being sent FROM Geyser TO the Java server (P→S)
 */
public class JavaEgressAdvice {

    @Advice.OnMethodEnter
    public static void onSendDownstreamPacket(@Advice.Argument(0) Object packet) {
        try {
            if (packet == null) return;

            Class<?> packetClass = packet.getClass();
            String packetName = packetClass.getSimpleName();

            // Get packet ID
            int packetId = getPacketId(packet);

            // Serialize
            byte[] data = serializePacket(packet);

            PacketCaptureAgent.recordPacket(
                "P→S",    // Direction: Proxy to Server
                "Java",   // Protocol
                packetId,
                packetName,
                "Play",
                data
            );
        } catch (Exception e) {
            // Silently ignore
        }
    }

    private static int getPacketId(Object packet) {
        try {
            // MCProtocolLib packets may have different method names
            for (String methodName : new String[]{"getPacketId", "getId"}) {
                try {
                    java.lang.reflect.Method method = packet.getClass().getMethod(methodName);
                    return (int) method.invoke(packet);
                } catch (NoSuchMethodException ignored) {}
            }
        } catch (Exception e) {}
        return -1;
    }

    private static byte[] serializePacket(Object packet) {
        try {
            return packet.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8);
        } catch (Exception e) {
            return null;
        }
    }
}
