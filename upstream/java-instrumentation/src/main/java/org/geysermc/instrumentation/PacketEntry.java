package org.geysermc.instrumentation;

import com.google.gson.annotations.SerializedName;
import java.io.ByteArrayOutputStream;
import java.util.Base64;

/**
 * Represents a captured packet entry in the timeline
 *
 * Format includes multiple representations for different use cases:
 * - Human-readable fields (id, name, size) for debugging
 * - payload_base64: Raw packet payload without framing (base64)
 * - framed_base64: Complete wire-ready format with length prefix (base64)
 *
 * The framed_base64 field can be sent directly over the wire without
 * any additional conversion - just base64 decode and send.
 *
 * JSON format:
 * {
 *   "ts": 21052,
 *   "dir": "S→P",
 *   "proto": "Java",
 *   "id": 46,
 *   "name": "ClientboundLoginPacket",
 *   "state": "Play",
 *   "size": 128,
 *   "payload_base64": "...",   // Raw payload bytes in base64
 *   "framed_base64": "..."     // [length varint][packet_id varint][payload] in base64
 * }
 */
public class PacketEntry {
    @SerializedName("ts")
    private long timestamp;

    @SerializedName("dir")
    private String direction;

    @SerializedName("proto")
    private String protocol;

    @SerializedName("id")
    private int packetId;

    @SerializedName("name")
    private String name;

    @SerializedName("state")
    private String state;

    @SerializedName("size")
    private int size;

    /**
     * Raw packet payload in base64 (without packet ID or length prefix)
     * This is the data that packet.serialize() produces.
     */
    @SerializedName("payload_base64")
    private String payloadBase64;

    /**
     * Complete wire-ready packet in base64
     * For Java: [length varint][packet_id varint][payload]
     * Can be decoded and sent directly over TCP without any conversion.
     */
    @SerializedName("framed_base64")
    private String framedBase64;

    /**
     * Legacy field for backwards compatibility - JSON array of unsigned bytes
     * @deprecated Use payload_base64 instead
     */
    @SerializedName("data")
    private int[] data;

    public PacketEntry(long timestamp, String direction, String protocol, int packetId,
                       String name, String state, int size, byte[] rawPayload) {
        this.timestamp = timestamp;
        this.direction = direction;
        this.protocol = protocol;
        this.packetId = packetId;
        this.name = name;
        this.state = state;
        this.size = size;

        if (rawPayload != null && rawPayload.length > 0) {
            // Store payload as base64
            this.payloadBase64 = Base64.getEncoder().encodeToString(rawPayload);

            // Build framed version for Java protocol
            // Format: [length varint][packet_id varint][payload]
            if ("Java".equals(protocol)) {
                try {
                    ByteArrayOutputStream baos = new ByteArrayOutputStream();

                    // Build inner packet: [packet_id varint][payload]
                    byte[] packetIdBytes = writeVarInt(packetId);
                    byte[] innerPacket = new byte[packetIdBytes.length + rawPayload.length];
                    System.arraycopy(packetIdBytes, 0, innerPacket, 0, packetIdBytes.length);
                    System.arraycopy(rawPayload, 0, innerPacket, packetIdBytes.length, rawPayload.length);

                    // Build framed packet: [length varint][inner packet]
                    byte[] lengthBytes = writeVarInt(innerPacket.length);
                    baos.write(lengthBytes);
                    baos.write(innerPacket);

                    this.framedBase64 = Base64.getEncoder().encodeToString(baos.toByteArray());
                } catch (Exception e) {
                    // Fallback: just use payload
                    this.framedBase64 = this.payloadBase64;
                }
            } else {
                // For Bedrock, framing is different - just store payload for now
                this.framedBase64 = this.payloadBase64;
            }

            // Legacy: int array for backwards compatibility
            this.data = new int[rawPayload.length];
            for (int i = 0; i < rawPayload.length; i++) {
                this.data[i] = rawPayload[i] & 0xFF;
            }
        } else {
            this.payloadBase64 = "";
            this.framedBase64 = "";
            this.data = new int[0];
        }
    }

    /**
     * Write a VarInt to bytes
     */
    private static byte[] writeVarInt(int value) {
        ByteArrayOutputStream baos = new ByteArrayOutputStream(5);
        while ((value & ~0x7F) != 0) {
            baos.write((value & 0x7F) | 0x80);
            value >>>= 7;
        }
        baos.write(value);
        return baos.toByteArray();
    }

    // Getters
    public long getTimestamp() { return timestamp; }
    public String getDirection() { return direction; }
    public String getProtocol() { return protocol; }
    public int getPacketId() { return packetId; }
    public String getName() { return name; }
    public String getState() { return state; }
    public int getSize() { return size; }
    public String getPayloadBase64() { return payloadBase64; }
    public String getFramedBase64() { return framedBase64; }
    public int[] getData() { return data; }
}
