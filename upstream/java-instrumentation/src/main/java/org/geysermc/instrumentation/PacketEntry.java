package org.geysermc.instrumentation;

import com.google.gson.annotations.SerializedName;
import java.util.HashMap;
import java.util.Map;

/**
 * Represents a captured packet entry in the timeline
 *
 * Matches the JSONL format from Rust Geyserite:
 * {"ts":21052,"dir":"C→P","proto":"Bedrock","id":193,"name":"RequestNetworkSettings","state":"...","size":4,"data":{...}}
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
    private Map<String, Object> data;

    public PacketEntry(long timestamp, String direction, String protocol, int packetId,
                       String name, String state, int size) {
        this.timestamp = timestamp;
        this.direction = direction;
        this.protocol = protocol;
        this.packetId = packetId;
        this.name = name;
        this.state = state;
        this.size = size;
        this.data = new HashMap<>();
        this.data.put("size", size);
    }

    public void addData(String key, Object value) {
        this.data.put(key, value);
    }

    // Getters
    public long getTimestamp() { return timestamp; }
    public String getDirection() { return direction; }
    public String getProtocol() { return protocol; }
    public int getPacketId() { return packetId; }
    public String getName() { return name; }
    public String getState() { return state; }
    public int getSize() { return size; }
    public Map<String, Object> getData() { return data; }
}
