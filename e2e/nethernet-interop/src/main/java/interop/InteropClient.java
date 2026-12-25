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
import org.jose4j.jws.JsonWebSignature;
import org.jose4j.jwt.JwtClaims;

import java.io.ByteArrayOutputStream;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.spec.ECGenParameterSpec;
import java.time.Duration;
import java.time.Instant;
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
 * InteropClient geyserite HOST PORT PROTOCOL [world]
 *     ping, join and log in: with nonsense, properly (and on into the world of the Java server), and with somebody else's login
 * InteropClient echo HOST PORT                 ping, join, messages of many sizes against the nethernet_echo example
 * </pre>
 */
public final class InteropClient {
    private static final int REQUEST_NETWORK_SETTINGS = 193;
    private static final int NETWORK_SETTINGS = 143;
    private static final int LOGIN = 1;
    private static final int PLAY_STATUS = 2;
    private static final int DISCONNECT = 5;
    private static final int RESOURCE_PACKS_INFO = 6;
    private static final int RESOURCE_PACK_RESPONSE = 8;
    private static final int START_GAME = 11;
    private static final int PLAYER_SPAWN = 3;
    private static final int SELF_SIGNED = 2;

    /** What the current connection saw. An earlier one may still report that it closed, to its own queue. */
    private BlockingQueue<Object> events;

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

        switch (mode) {
            case "geyserite" -> geyserite(server, Integer.parseInt(args[3]), args.length > 4 && args[4].equals("world"));
            case "echo" -> echo(join(server, new Player("Interop")));
            default -> throw new IllegalArgumentException(mode);
        }
    }

    private Channel join(InetSocketAddress server, Player player) throws Exception {
        BlockingQueue<Object> events = new LinkedBlockingQueue<>();
        this.events = events;
        EventLoopGroup group = new NioEventLoopGroup(1);
        long started = System.nanoTime();
        Channel channel = new Bootstrap().group(group)
                .channelFactory(() -> new NetherNetClientChannel(new NetherNetHTTPClientSignaling()))
                .option(NetherChannelOption.NETHER_CLIENT_IDENTITY, player.identity())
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

        return channel;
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

    private void geyserite(InetSocketAddress server, int protocol, boolean world) throws Exception {
        Player player = new Player("Interop");

        // Far larger than a segment even after compression, so the answer proves that Geyserite put it
        // together, took the compression prefix and read the packet
        byte[] noise = new byte[60_000];
        new Random(1).nextBytes(noise);
        Channel nonsense = join(server, player);
        negotiate(nonsense, protocol);
        login(nonsense, protocol, Base64.getEncoder().encodeToString(noise), "a.b.c");
        expectRefusal("A LOGIN OF NONSENSE");

        // NetherNet needs no Bedrock encryption, so the login goes on without a handshake
        Channel own = join(server, player);
        negotiate(own, protocol);
        login(own, protocol, player.token(), player.clientData());
        byte[] status = nextPacket();
        expect(PLAY_STATUS, status);
        if (!Arrays.equals(new byte[] {PLAY_STATUS, 0, 0, 0, 0}, status)) {
            throw new IllegalStateException("Expected a successful login, got status " + Arrays.toString(status));
        }
        expect(RESOURCE_PACKS_INFO, nextPacket());
        System.out.println("THE PLAYER'S OWN LOGIN is accepted without a handshake, resource packs follow");
        if (world) {
            enterWorld(own);
        }
        own.close().sync();

        // Valid in itself, but the transport was opened with another key
        Channel stolen = join(server, new Player("Thief"));
        negotiate(stolen, protocol);
        login(stolen, protocol, player.token(), player.clientData());
        expectRefusal("SOMEBODY ELSE'S LOGIN");
    }

    /** Goes on until the player stands in the world of the Java server, whose packets take many segments. */
    private void enterWorld(Channel channel) throws Exception {
        send(channel, true, packsAnswer(2, "downloadingfinished"));
        send(channel, true, packsAnswer(3, "resourcepackstackfinished"));

        int messages = 0, packets = 0, largest = 0;
        boolean started = false, spawned = false;
        while (!spawned) {
            if (!(next() instanceof Received received)) {
                throw new IllegalStateException("Closed on the way into the world");
            }
            messages++;
            largest = Math.max(largest, received.bytes.length);
            byte[] rest = decompress(received.bytes);
            while (rest.length > 0) {
                byte[] packet = packet(rest);
                packets++;
                started |= id(packet) == START_GAME;
                spawned |= id(packet) == PLAY_STATUS && packet[4] == PLAYER_SPAWN;
                if (id(packet) == DISCONNECT) {
                    throw new IllegalStateException("Refused on the way into the world: " + printable(packet));
                }
                rest = Arrays.copyOfRange(rest, batch(packet).length, rest.length);
            }
        }
        System.out.println("IN THE WORLD after " + packets + " packets in " + messages + " messages, the largest of "
                + largest + " bytes");
        if (!started || largest <= 9_999) {
            throw new IllegalStateException("Expected a started game and a message of several segments");
        }
    }

    /** As written since protocol 2168: the status, its name again, and no packs. */
    private static byte[] packsAnswer(int status, String name) {
        ByteArrayOutputStream answer = new ByteArrayOutputStream();
        varint(answer, RESOURCE_PACK_RESPONSE);
        varint(answer, status);
        varint(answer, name.length());
        answer.writeBytes(name.getBytes(StandardCharsets.US_ASCII));
        varint(answer, 0);
        return uncompressed(answer.toByteArray());
    }

    private static byte[] uncompressed(byte[] packet) {
        byte[] framed = batch(packet);
        byte[] prefixed = new byte[framed.length + 1];
        prefixed[0] = (byte) 0xFF; // which a client may always send
        System.arraycopy(framed, 0, prefixed, 1, framed.length);
        return prefixed;
    }

    private void negotiate(Channel channel, int protocol) throws Exception {
        ByteArrayOutputStream request = new ByteArrayOutputStream();
        varint(request, REQUEST_NETWORK_SETTINGS);
        intBe(request, protocol);
        send(channel, true, batch(request.toByteArray()));

        byte[] settings = packet(((Received) next()).bytes);
        expect(NETWORK_SETTINGS, settings);
        int threshold = (settings[2] & 0xFF) | (settings[3] & 0xFF) << 8;
        int algorithm = (settings[4] & 0xFF) | (settings[5] & 0xFF) << 8;
        System.out.println("NETWORK SETTINGS threshold=" + threshold + " algorithm=" + algorithm);
    }

    private void login(Channel channel, int protocol, String token, String clientData) throws Exception {
        byte[] identity = ("{\"AuthenticationType\":" + SELF_SIGNED + ",\"Token\":\"" + token + "\",\"Certificate\":\"\"}")
                .getBytes(StandardCharsets.UTF_8);
        byte[] client = clientData.getBytes(StandardCharsets.UTF_8);
        ByteArrayOutputStream connection = new ByteArrayOutputStream();
        intLe(connection, identity.length);
        connection.writeBytes(identity);
        intLe(connection, client.length);
        connection.writeBytes(client);

        ByteArrayOutputStream login = new ByteArrayOutputStream();
        varint(login, LOGIN);
        intBe(login, protocol);
        varint(login, connection.size());
        login.writeBytes(connection.toByteArray());
        byte[] message = uncompressed(login.toByteArray());
        send(channel, true, message);
        System.out.println("SENT LOGIN of " + message.length + " bytes");
    }

    /** The server has to say why, and close only once that arrived. */
    private void expectRefusal(String what) throws Exception {
        byte[] refused = nextPacket();
        expect(DISCONNECT, refused);
        Object reason = next();
        System.out.println(what + " is refused: " + printable(refused) + ", then " + reason);
        if (!"CLOSED_BY_REMOTE_PEER".equals(String.valueOf(reason))) {
            throw new IllegalStateException("Expected a clean close, got " + reason);
        }
    }

    /** The first packet of the next message once compression is negotiated. */
    private byte[] nextPacket() throws Exception {
        Object event = next();
        if (event instanceof Received received) {
            return packet(decompress(received.bytes));
        }
        throw new IllegalStateException("The server closed without saying why: " + event);
    }

    /** Somebody without an Xbox account. The transport and the login are signed with the same key. */
    private static final class Player {
        private final KeyPair key;
        private final String name;

        Player(String name) throws Exception {
            KeyPairGenerator generator = KeyPairGenerator.getInstance("EC");
            generator.initialize(new ECGenParameterSpec("secp384r1"));
            this.key = generator.generateKeyPair();
            this.name = name;
        }

        OperatorIdentity identity() throws Exception {
            return new OperatorIdentity(this.key.getPrivate(), this.key.getPublic(),
                    Instant.now().plus(Duration.ofHours(1)), "interop").forPlayer("2535400000000001", this.name);
        }

        String token() throws Exception {
            JwtClaims claims = new JwtClaims();
            claims.setClaim("cpk", IdentityUtils.encodePublicKey(this.key.getPublic()));
            claims.setClaim("xid", "2535400000000001");
            claims.setClaim("xname", this.name);
            claims.setExpirationTimeMinutesInTheFuture(60);
            return sign(claims.toJson());
        }

        String clientData() throws Exception {
            String skin = Base64.getEncoder().encodeToString(new byte[64 * 64 * 4]);
            // The letters need both digits in which base64url differs from base64, wherever they end up
            return sign("{\"DeviceModel\":\"~~~???~~~???\u00ff\u00ff\u00ff\",\"DeviceOS\":1,\"GameVersion\":\"1.26.40\","
                    + "\"LanguageCode\":\"en_US\",\"SkinId\":\"interop\",\"SkinImageWidth\":64,\"SkinImageHeight\":64,"
                    + "\"SkinData\":\"" + skin + "\"}");
        }

        private String sign(String payload) throws Exception {
            JsonWebSignature jws = new JsonWebSignature();
            jws.setPayload(payload);
            jws.setKey(this.key.getPrivate());
            jws.setAlgorithmHeaderValue("ES384");
            jws.setHeader("x5u", IdentityUtils.encodePublicKey(this.key.getPublic()));
            return jws.getCompactSerialization();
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
