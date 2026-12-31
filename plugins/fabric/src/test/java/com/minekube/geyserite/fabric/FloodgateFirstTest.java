package com.minekube.geyserite.fabric;

import static org.junit.jupiter.api.Assertions.assertEquals;

import io.netty.bootstrap.ServerBootstrap;
import io.netty.buffer.ByteBuf;
import io.netty.channel.Channel;
import io.netty.channel.ChannelHandlerContext;
import io.netty.channel.ChannelInboundHandlerAdapter;
import io.netty.channel.ChannelInitializer;
import io.netty.channel.EventLoopGroup;
import io.netty.channel.MultiThreadIoEventLoopGroup;
import io.netty.channel.nio.NioIoHandler;
import io.netty.channel.socket.nio.NioServerSocketChannel;
import java.net.InetAddress;
import java.net.Socket;
import java.util.List;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/** With real connections, and something in the place of Floodgate that is always too slow. */
class FloodgateFirstTest {
    private final EventLoopGroup accepts = new MultiThreadIoEventLoopGroup(1, NioIoHandler.newFactory());
    private final EventLoopGroup reads = new MultiThreadIoEventLoopGroup(1, NioIoHandler.newFactory());
    private final CountDownLatch read = new CountDownLatch(1);
    /** Who has seen each byte, in their order */
    private final BlockingQueue<String> seen = new LinkedBlockingQueue<>();
    private Channel server;

    @BeforeEach
    void open() {
        server = new ServerBootstrap()
                .group(accepts, reads)
                .channel(NioServerSocketChannel.class)
                .childHandler(new ChannelInitializer<>() {
                    @Override
                    protected void initChannel(Channel connection) {
                        connection.pipeline().addLast("minecraft", new Reader("minecraft"));
                    }
                })
                .bind(InetAddress.getLoopbackAddress(), 0)
                .syncUninterruptibly()
                .channel();
    }

    @AfterEach
    void close() {
        for (EventLoopGroup group : List.of(accepts, reads)) {
            group.shutdownGracefully(0, 5, TimeUnit.SECONDS).syncUninterruptibly();
        }
    }

    @Test
    void floodgateSeesTheFirstPacket() throws Exception {
        // Like Floodgate, which so comes after everything that Minecraft adds, however long that takes
        floodgate(connection -> connection.pipeline().addLast(new ChannelInitializer<>() {
            @Override
            protected void initChannel(Channel ready) {
                ready.pipeline().addBefore("minecraft", "floodgate", new Reader("floodgate"));
            }
        }));
        joins("floodgate 1", "minecraft 1", "floodgate 2", "minecraft 2");
    }

    @Test
    void aBrokenFloodgateDoesNotStopTheConnection() throws Exception {
        floodgate(connection -> {
            throw new IllegalStateException("broken");
        });
        joins("minecraft 1", "minecraft 2");
    }

    @Test
    void changesNothingWithoutFloodgate() throws Exception {
        List<String> before = server.pipeline().names();
        FloodgateFirst.install(server);
        assertEquals(before, server.pipeline().names());
        joins("minecraft 1", "minecraft 2");
    }

    private interface Floodgate {
        void add(Channel connection);
    }

    private void floodgate(Floodgate floodgate) {
        server.pipeline().addFirst(FloodgateFirst.FLOODGATE, new ChannelInboundHandlerAdapter() {
            @Override
            public void channelRead(ChannelHandlerContext context, Object message) throws Exception {
                context.fireChannelRead(message);
                // So long that the first packet has gone past, if anybody reads it already
                read.await(300, TimeUnit.MILLISECONDS);
                floodgate.add((Channel) message);
            }
        });
        FloodgateFirst.install(server);
        // Until its thread has added both, connections go past them
        server.eventLoop().submit(() -> {}).syncUninterruptibly();
    }

    private void joins(String... expected) throws Exception {
        try (Socket player = new Socket()) {
            player.connect(server.localAddress());
            player.getOutputStream().write(1);
            for (int i = 0; i < expected.length; i++) {
                if (i == expected.length / 2) {
                    player.getOutputStream().write(2);
                }
                assertEquals(expected[i], seen.poll(10, TimeUnit.SECONDS));
            }
        }
    }

    private final class Reader extends ChannelInboundHandlerAdapter {
        private final String name;

        private Reader(String name) {
            this.name = name;
        }

        @Override
        public void channelRead(ChannelHandlerContext context, Object message) {
            ByteBuf bytes = (ByteBuf) message;
            seen.add(name + " " + bytes.getByte(bytes.readerIndex()));
            read.countDown();
            if (name.equals("minecraft")) {
                bytes.release();
            } else {
                context.fireChannelRead(message);
            }
        }
    }
}
