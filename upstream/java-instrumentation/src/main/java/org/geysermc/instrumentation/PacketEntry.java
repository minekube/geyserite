package org.geysermc.instrumentation;

import com.google.gson.annotations.SerializedName;

/**
 * Represents a captured packet entry in the timeline
 *
 * Matches the JSONL format from Rust Geyserite:
 * {"ts":21052,"dir":"C→P","proto":"Bedrock","id":193,"name":"RequestNetworkSettings","state":"...","size":4,"data":[...]}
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

    @SerializedName("data")
    private int[] data; // Raw bytes as int array for JSON compatibility

    public PacketEntry(long timestamp, String direction, String protocol, int packetId,
                       String name, String state, int size, byte[] rawBytes) {
        this.timestamp = timestamp;
        this.direction = direction;
        this.protocol = protocol;
        this.packetId = packetId;
        this.name = name;
        this.state = state;
        this.size = size;

        // Convert bytes to int array for JSON serialization
        if (rawBytes != null && rawBytes.length > 0) {
            this.data = new int[rawBytes.length];
            for (int i = 0; i < rawBytes.length; i++) {
                this.data[i] = rawBytes[i] & 0xFF; // Convert to unsigned
            }
        } else {
            this.data = new int[0];
        }
    }

    // Getters
    public long getTimestamp() { return timestamp; }
    public String getDirection() { return direction; }
    public String getProtocol() { return protocol; }
    public int getPacketId() { return packetId; }
    public String getName() { return name; }
    public String getState() { return state; }
    public int getSize() { return size; }
    public int[] getData() { return data; }
}
