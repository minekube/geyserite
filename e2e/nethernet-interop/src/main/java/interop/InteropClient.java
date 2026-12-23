package interop;

import io.netty.bootstrap.Bootstrap;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import io.netty.channel.Channel;
import io.netty.channel.ChannelHandlerContext;
import io.netty.channel.ChannelInboundHandlerAdapter;
import io.netty.channel.EventLoopGroup;
import io.netty.channel.nio.NioEventLoopGroup;
import org.cloudburstmc.netty.channel.nethernet.NetherNetClientChannel;
import org.cloudburstmc.netty.channel.nethernet.NetherNetPacket;
import org.cloudburstmc.netty.channel.nethernet.config.NetherChannelOption;
import org.cloudburstmc.netty.channel.nethernet.signaling.HttpSignalingSettings;
import org.cloudburstmc.netty.channel.nethernet.signaling.NetherNetHTTPClientSignaling;
import org.cloudburstmc.netty.util.nethernet.IdentityUtils;
import org.cloudburstmc.netty.util.nethernet.OperatorIdentity;
import org.cloudburstmc.netty.util.nethernet.TokenTrust;
import org.jose4j.jwt.JwtClaims;

import java.io.ByteArrayOutputStream;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Base64;
import java.util.Random;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.zip.Inflater;

/**
 * Joins a server with CloudburstMC's own NetherNet client, so that the server is measured against the
 * real implementation (libdatachannel, Netty, jose4j) and never against itself.
 *
 * <pre>
 * InteropClient geyserite HOST PORT PROTOCOL   ping, join, RequestNetworkSettings, then a login larger than one segment
 * InteropClient echo HOST PORT                 ping, join, messages of many sizes against the echo server of the Rust tests
 * </pre>
 */
public final class InteropClient {
    private static final int REQUEST_NETWORK_SETTINGS = 193;
    private static final int NETWORK_SETTINGS = 143;
    private static final int LOGIN = 1;
    private static final int PLAY_STATUS = 2;
    private static final int DISCONNECT = 5;

    private final BlockingQueue<Object> events = new LinkedBlockingQueue<>();

    public static void main(String[] args) throws Exception {
        int exit = 0;
        try {
            new InteropClient().run(args);
            System.out.println("INTEROP OK");
        } catch (Throwable failure) {
            failure.printStackTrace();
            System.out.println("INTEROP FAILED: " + failure);
            exit = 1;
        }
        System.out.flush();
        Runtime.getRuntime().halt(exit); // libdatachannel's threads outlive main
    }

    private void run(String[] args) throws Exception {
        String mode = args[0];
        InetSocketAddress server = new InetSocketAddress(args[1], Integer.parseInt(args[2]));

        var probe = NetherNetHTTPClientSignaling.probe(server, HttpSignalingSettings.DEFAULT).get(10, TimeUnit.SECONDS);
        System.out.println("PING " + probe.scheme() + " " + probe.motd().toJson());

        OperatorIdentity identity = OperatorIdentity.generate("interop");
        EventLoopGroup group = new NioEventLoopGroup(1);
        long started = System.nanoTime();
        Channel channel = new Bootstrap().group(group)
                .channelFactory(() -> new NetherNetClientChannel(new NetherNetHTTPClientSignaling()))
                .option(NetherChannelOption.NETHER_CLIENT_IDENTITY, identity.forPlayer("2535400000000001", "Interop"))
                // Checks the signature the answer carries over its fingerprints. A server's own token has no
                // expiry, which ANY would demand, so the token itself is read here instead
                .option(NetherChannelOption.NETHER_CLIENT_SERVER_TRUST, serverTrust())
                .handler(new ChannelInboundHandlerAdapter() {
                    private boolean reliable;

                    @Override
                    public void userEventTriggered(ChannelHandlerContext ctx, Object event) {
                        if (event instanceof NetherNetPacket.Delivery delivery) {
                            this.reliable = delivery.reliable();
                        } else {
                            events.add(event);
                        }
                    }

                    @Override
                    public void channelRead(ChannelHandlerContext ctx, Object message) {
                        ByteBuf buf = (ByteBuf) message;
                        byte[] bytes = new byte[buf.readableBytes()];
                        buf.readBytes(bytes);
                        buf.release();
                        events.add(new Received(this.reliable, bytes));
                    }

                    @Override
                    public void channelInactive(ChannelHandlerContext ctx) {
                        events.add("closed");
                    }

                    @Override
                    public void exceptionCaught(ChannelHandlerContext ctx, Throwable cause) {
                        events.add(cause);
                    }
                })
                .connect(server).sync().channel();
        System.out.println("JOINED " + channel.localAddress() + " -> " + channel.remoteAddress() + " in "
                + (System.nanoTime() - started) / 1_000_000 + " ms");

        switch (mode) {
            case "geyserite" -> geyserite(channel, Integer.parseInt(args[3]));
            case "echo" -> echo(channel);
            default -> throw new IllegalArgumentException(mode);
        }
    }

    private static TokenTrust serverTrust() {
        return identity -> {
            String payload = identity.assertion().token().split("\\.")[1];
            var claims = JwtClaims.parse(
                    new String(Base64.getUrlDecoder().decode(payload), StandardCharsets.UTF_8));
            // Signed by the very key it names
            TokenTrust.pinnedTo(IdentityUtils.decodePublicKey(claims.getClaimValueAsString("cpk"))).claims(identity);
            System.out.println("SERVER IDENTITY " + claims.getIssuer());
            return claims;
        };
    }

    private void geyserite(Channel channel, int protocol) throws Exception {
        ByteArrayOutputStream request = new ByteArrayOutputStream();
        varint(request, REQUEST_NETWORK_SETTINGS);
        intBe(request, protocol);
        send(channel, true, batch(request.toByteArray()));

        byte[] settings = packet(((Received) next()).bytes);
        expect(NETWORK_SETTINGS, settings);
        int threshold = (settings[2] & 0xFF) | (settings[3] & 0xFF) << 8;
        int algorithm = (settings[4] & 0xFF) | (settings[5] & 0xFF) << 8;
        System.out.println("NETWORK SETTINGS threshold=" + threshold + " algorithm=" + algorithm + " bytes=" + settings.length);

        // Not a valid login. It is far larger than a segment even after compression, so the answer proves that
        // Geyserite put it together, took the compression prefix and read the packet
        byte[] noise = new byte[60_000];
        new Random(1).nextBytes(noise);
        String token = Base64.getEncoder().encodeToString(noise);
        String chain = "{\"AuthenticationType\":2,\"Token\":\"\",\"Certificate\":\"" + token + "\"}";
        ByteArrayOutputStream login = new ByteArrayOutputStream();
        varint(login, LOGIN);
        intBe(login, protocol);
        ByteArrayOutputStream connection = new ByteArrayOutputStream();
        intLe(connection, chain.length());
        connection.writeBytes(chain.getBytes(StandardCharsets.UTF_8));
        intLe(connection, 5);
        connection.writeBytes("a.b.c".getBytes(StandardCharsets.UTF_8));
        varint(login, connection.size());
        login.writeBytes(connection.toByteArray());
        byte[] framed = batch(login.toByteArray());
        byte[] prefixed = new byte[framed.length + 1];
        prefixed[0] = (byte) 0xFF; // uncompressed, as sent below the threshold
        System.arraycopy(framed, 0, prefixed, 1, framed.length);
        send(channel, true, prefixed);
        System.out.println("SENT LOGIN of " + prefixed.length + " bytes");

        Object answer = next();
        if (answer instanceof Received received) {
            byte[] refused = packet(decompress(received.bytes));
            System.out.println("LOGIN ANSWER packet " + id(refused) + ", " + refused.length + " bytes: " + printable(refused));
            if (id(refused) != DISCONNECT && id(refused) != PLAY_STATUS) {
                throw new IllegalStateException("Expected a refusal, got packet " + id(refused));
            }
            answer = next();
        } else {
            throw new IllegalStateException("The server closed without saying why: " + answer);
        }
        System.out.println("THEN " + answer);
        if (!"CLOSED_BY_REMOTE_PEER".equals(String.valueOf(answer))) {
            throw new IllegalStateException("Expected a clean close, got " + answer);
        }
    }

    private void echo(Channel channel) throws Exception {
        Random random = new Random(7);
        // Around the segment and the largest message the countdown allows
        int[] sizes = {2, 3, 1200, 9_998, 9_999, 10_000, 19_998, 19_999, 100_000, 1_000_000, 256 * 9_999};
        for (int size : sizes) {
            byte[] packet = new byte[size - (size < 128 + 1 ? 1 : size < 16_384 + 2 ? 2 : size < 2_097_152 + 3 ? 3 : 4)];
            random.nextBytes(packet);
            byte[] message = batch(packet);
            if (message.length != size) {
                throw new IllegalStateException("Meant to send " + size + ", got " + message.length);
            }
            long started = System.nanoTime();
            send(channel, true, message);
            Received received = (Received) next();
            if (!received.reliable || !Arrays.equals(message, received.bytes)) {
                throw new IllegalStateException("Echo of " + size + " bytes differs, got " + received.bytes.length);
            }
            System.out.println("ECHO " + size + " bytes in " + (System.nanoTime() - started) / 1_000 + " us");
        }

        // Many in flight, in order
        int count = 2_000;
        long bytes = 0;
        long started = System.nanoTime();
        for (int i = 0; i < count; i++) {
            byte[] message = numbered(i);
            bytes += message.length;
            send(channel, true, message);
        }
        for (int i = 0; i < count; i++) {
            if (!Arrays.equals(numbered(i), ((Received) next()).bytes)) {
                throw new IllegalStateException("Message " + i + " is out of order or damaged");
            }
        }
        System.out.println("ECHO " + count + " messages, " + bytes + " bytes, in order in "
                + (System.nanoTime() - started) / 1_000_000 + " ms");

        // Taken from the unreliable channel, answered on the reliable one like everything a session sends
        byte[] datagram = batch(new byte[9_997]);
        send(channel, false, datagram);
        if (!Arrays.equals(datagram, ((Received) next()).bytes)) {
            throw new IllegalStateException("The echo of an unreliable message differs");
        }
        System.out.println("ECHO an unreliable message of " + datagram.length + " bytes");

        // The server answers with a last message and closes at once: nothing may be lost
        send(channel, true, batch("close".getBytes(StandardCharsets.US_ASCII)));
        Received last = (Received) next();
        Object reason = next();
        System.out.println("LAST MESSAGE " + last.bytes.length + " bytes, then " + reason);
        if (last.bytes.length != 500_003 || !"CLOSED_BY_REMOTE_PEER".equals(String.valueOf(reason))) {
            throw new IllegalStateException("Expected 500003 bytes and a clean close");
        }
    }

    private static byte[] numbered(int i) {
        byte[] packet = new byte[2 + i * 7 % 12_000];
        Arrays.fill(packet, (byte) i);
        packet[0] = (byte) (i >> 8);
        return batch(packet);
    }

    private record Received(boolean reliable, byte[] bytes) {
    }

    private Object next() throws Exception {
        Object event = this.events.poll(20, TimeUnit.SECONDS);
        if (event == null) {
            throw new IllegalStateException("Nothing arrived for 20 s");
        }
        if (event instanceof Throwable failure) {
            throw new IllegalStateException(failure);
        }
        return event;
    }

    private static void send(Channel channel, boolean reliable, byte[] bytes) throws Exception {
        channel.writeAndFlush(new NetherNetPacket(Unpooled.wrappedBuffer(bytes), reliable)).sync();
    }

    /** One packet as a batch: a varint length, then the packet. No 0xFE, as on RakNet. */
    private static byte[] batch(byte[] packet) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        varint(out, packet.length);
        out.writeBytes(packet);
        return out.toByteArray();
    }

    /** The first packet of a batch. */
    private static byte[] packet(byte[] batch) {
        int length = 0, shift = 0, at = 0;
        do {
            length |= (batch[at] & 0x7F) << shift;
            shift += 7;
        } while ((batch[at++] & 0x80) != 0);
        return Arrays.copyOfRange(batch, at, at + length);
    }

    private static byte[] decompress(byte[] batch) throws Exception {
        byte[] body = Arrays.copyOfRange(batch, 1, batch.length);
        if ((batch[0] & 0xFF) == 0xFF) {
            return body;
        }
        if (batch[0] != 0) {
            throw new IllegalStateException("Unexpected compression prefix " + batch[0]);
        }
        Inflater inflater = new Inflater(true);
        inflater.setInput(body);
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] chunk = new byte[8192];
        int read;
        while ((read = inflater.inflate(chunk)) > 0) {
            out.write(chunk, 0, read);
        }
        return out.toByteArray();
    }

    private static int id(byte[] packet) {
        int id = packet[0] & 0x7F;
        if ((packet[0] & 0x80) != 0) {
            id |= (packet[1] & 0x7F) << 7;
        }
        return id & 0x3FF;
    }

    private static void expect(int id, byte[] packet) {
        if (id(packet) != id) {
            throw new IllegalStateException("Expected packet " + id + ", got " + id(packet));
        }
    }

    private static String printable(byte[] bytes) {
        return new String(bytes, StandardCharsets.UTF_8).replaceAll("\\p{Cntrl}", ".");
    }

    private static void varint(ByteArrayOutputStream out, int value) {
        while ((value & ~0x7F) != 0) {
            out.write(value & 0x7F | 0x80);
            value >>>= 7;
        }
        out.write(value);
    }

    private static void intBe(ByteArrayOutputStream out, int value) {
        out.write(value >> 24);
        out.write(value >> 16);
        out.write(value >> 8);
        out.write(value);
    }

    private static void intLe(ByteArrayOutputStream out, int value) {
        out.write(value);
        out.write(value >> 8);
        out.write(value >> 16);
        out.write(value >> 24);
    }
}
