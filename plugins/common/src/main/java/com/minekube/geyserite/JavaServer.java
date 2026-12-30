package com.minekube.geyserite;

import java.util.Set;

/**
 * Where the server listens for Java players.
 *
 * @param needsProxyProtocol whether it only takes connections that begin with the address of the player
 */
public record JavaServer(String address, int port, boolean needsProxyProtocol) {
    private static final Set<String> EVERYWHERE = Set.of("", "0.0.0.0", "::", "0:0:0:0:0:0:0:0");

    /**
     * The address to connect to. A server that listens everywhere is asked at the loopback address: Paper doesn't
     * throttle connections from there, and with any other one it would, as all Bedrock players come from the same.
     */
    public JavaServer {
        address = address == null || EVERYWHERE.contains(address) ? "127.0.0.1" : address;
    }
}
