package com.minekube.geyserite.fabric;

import io.netty.channel.Channel;
import io.netty.channel.ChannelHandlerContext;
import io.netty.channel.ChannelInboundHandlerAdapter;

/**
 * Reads nothing from a new connection until Floodgate is part of it.
 *
 * <p>Floodgate adds itself to a connection when another thread may already read it. If the first packet is faster,
 * Floodgate never sees who joins, and the server wants a Java account from a Bedrock player. Geyserite is on the same
 * machine and sends that packet at once, so this happens to its players now and then.
 */
final class FloodgateFirst extends ChannelInboundHandlerAdapter {
    static final String FLOODGATE = "floodgate-init";

    private FloodgateFirst() {}

    /** Changes nothing if Floodgate doesn't wait for connections there. */
    static void install(Channel server) {
        if (server.pipeline().get(FLOODGATE) != null) {
            server.pipeline().addBefore(FLOODGATE, "geyserite-floodgate-first", new FloodgateFirst());
        }
    }

    @Override
    public void channelRead(ChannelHandlerContext context, Object message) {
        if (!(message instanceof Channel connection) || !connection.config().isAutoRead()) {
            context.fireChannelRead(message);
            return;
        }
        connection.config().setAutoRead(false);
        try {
            // Minecraft gives it to its thread in here, and then Floodgate adds itself
            context.fireChannelRead(message);
        } finally {
            // That thread does one after the other, so all of the above comes before this
            connection.eventLoop().execute(() -> connection.config().setAutoRead(true));
        }
    }
}
