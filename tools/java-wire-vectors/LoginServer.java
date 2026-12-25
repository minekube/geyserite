import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.security.SecureRandom;
import java.util.UUID;
import net.kyori.adventure.key.Key;
import net.kyori.adventure.text.Component;
import org.geysermc.mcprotocollib.auth.GameProfile;
import org.geysermc.mcprotocollib.network.Session;
import org.geysermc.mcprotocollib.network.compression.*;
import org.geysermc.mcprotocollib.network.crypt.*;
import org.geysermc.mcprotocollib.network.event.server.*;
import org.geysermc.mcprotocollib.network.event.session.*;
import org.geysermc.mcprotocollib.network.packet.Packet;
import org.geysermc.mcprotocollib.network.server.NetworkServer;
import org.geysermc.mcprotocollib.protocol.*;
import org.geysermc.mcprotocollib.protocol.data.ProtocolState;
import org.geysermc.mcprotocollib.protocol.data.game.entity.player.*;
import org.geysermc.mcprotocollib.protocol.packet.common.clientbound.*;
import org.geysermc.mcprotocollib.protocol.packet.common.serverbound.*;
import org.geysermc.mcprotocollib.protocol.packet.configuration.clientbound.*;
import org.geysermc.mcprotocollib.protocol.packet.configuration.serverbound.*;
import org.geysermc.mcprotocollib.protocol.packet.handshake.serverbound.*;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.*;
import org.geysermc.mcprotocollib.protocol.packet.login.ConnectionOptionsPacket;
import org.geysermc.mcprotocollib.protocol.packet.login.clientbound.*;
import org.geysermc.mcprotocollib.protocol.packet.login.serverbound.*;

/**
 * A server of MCProtocolLib on this computer, for crates/geyserite-core/examples/java_login_probe.rs.
 * It never asks the session server.
 *
 * Usage, like Vectors.java:
 *   java -cp out:LIB LoginServer PORT finished|options|plain
 *
 *   finished  encryption and compression start with LoginFinished, as the library itself does it
 *   options   they start before it, with ApplyOptions
 *   plain     only compression
 *
 * "finished" stops after LoginAcknowledged now and then: the library decrypts what comes right behind
 * that packet only if its handler was faster. Run it again then, the client does nothing wrong.
 */
public class LoginServer {
    public static void main(String[] args) {
        boolean early = args[1].equals("options");
        NetworkServer server = new NetworkServer(new InetSocketAddress("127.0.0.1", Integer.parseInt(args[0])), () -> {
            MinecraftProtocol protocol = new MinecraftProtocol();
            protocol.setUseDefaultListeners(!early);
            return protocol;
        });
        server.setGlobalFlag(MinecraftConstants.ENCRYPT_CONNECTION, !args[1].equals("plain"));
        server.setGlobalFlag(MinecraftConstants.SHOULD_AUTHENTICATE, false);
        server.setGlobalFlag(MinecraftConstants.SERVER_COMPRESSION_THRESHOLD, 64);
        server.setGlobalFlag(MinecraftConstants.SERVER_LOGIN_HANDLER_KEY, LoginServer::play);
        server.addListener(new ServerAdapter() {
            @Override public void sessionAdded(SessionAddedEvent event) {
                if (early) event.getSession().addListener(new EarlyOptions());
                event.getSession().addListener(new SessionAdapter() {
                    @Override public void packetReceived(Session session, Packet packet) {
                        System.out.println("received " + packet.getClass().getSimpleName());
                        if (packet instanceof ServerboundKeepAlivePacket keepAlive && keepAlive.getPingId() == 42) {
                            session.disconnect(Component.text("the login works"));
                        }
                    }
                    @Override public void disconnected(DisconnectedEvent event) {
                        System.out.println("disconnected " + event.getReason() + " " + event.getCause());
                    }
                });
            }
        });
        server.bind();
        System.out.println("listening");
    }

    /** A short packet, one above the threshold of the compression and one that wants an answer */
    static void play(Session session) {
        Key world = Key.key("minecraft:overworld");
        session.send(new ClientboundLoginPacket(1, false, new Key[]{world}, 20, 8, 8, false, true, false,
            new PlayerSpawnInfo(0, world, GameMode.SURVIVAL, GameMode.SURVIVAL, false, null, 0, 63), false, false));
        session.send(new ClientboundSystemChatPacket(Component.text("compressed ".repeat(500)), false));
        session.send(new ClientboundKeepAlivePacket(42));
    }

    /** As ServerListener, but with ApplyOptions */
    static class EarlyOptions extends SessionAdapter {
        SessionKeyExchange exchange;
        SessionKeys keys;
        String name;
        byte[] signature;

        @Override public void packetReceived(Session session, Packet packet) {
            MinecraftProtocol protocol = session.getPacketProtocol();
            if (packet instanceof ClientIntentionPacket) {
                protocol.setOutboundState(ProtocolState.LOGIN);
                session.switchInboundState(() -> protocol.setInboundState(ProtocolState.LOGIN));
            } else if (packet instanceof ServerboundHelloPacket hello) {
                name = hello.getUsername();
                exchange = new SessionKeyExchange.ServerSideFactory(new SecureRandom(), 60_000)
                    .createServerSide(session.getChannel().id(), "server", protocol.getCodec().getProtocolVersion(), false);
                session.send(new ClientboundKeyPacket(exchange.commonInfo().salt(), "server", exchange.publicKey(), false));
            } else if (packet instanceof ServerboundKeyPacket key) {
                try {
                    keys = exchange.createSessionKeys(new PublicPeerInfo(key.getClientKey(), name));
                } catch (Exception e) {
                    throw new IllegalStateException(e);
                }
                signature = keys.computeIntegrityDigest();
                if (!java.security.MessageDigest.isEqual(signature, key.getSignature())) throw new IllegalStateException("signature");
                session.send(new ClientboundSetupCompressionPacket(64));
                session.send(new ClientboundApplyOptionsPacket(ConnectionOptionsPacket.create(true, true)));
            } else if (packet instanceof ServerboundOptionsAppliedPacket) {
                IVPair seeds = new IVPair(signature);
                try {
                    session.setEncryption(new EncryptionConfig(new AESEncryption(keys.streamBToA(), keys.streamAToB(), seeds.clientToServer(), seeds.serverToClient())));
                } catch (java.security.GeneralSecurityException e) {
                    throw new IllegalStateException(e);
                }
                session.setCompression(new CompressionConfig(64, new ZlibCompression(), true));
                UUID id = UUID.nameUUIDFromBytes(("OfflinePlayer:" + name).getBytes(StandardCharsets.UTF_8));
                session.send(new ClientboundLoginFinishedPacket(new GameProfile(id, name), UUID.randomUUID(), ConnectionOptionsPacket.create(false, false)));
            } else if (packet instanceof ServerboundLoginAcknowledgedPacket) {
                protocol.setOutboundState(ProtocolState.CONFIGURATION);
                session.switchInboundState(() -> protocol.setInboundState(ProtocolState.CONFIGURATION));
                session.send(new ClientboundFinishConfigurationPacket());
            } else if (packet instanceof ServerboundFinishConfigurationPacket) {
                protocol.setOutboundState(ProtocolState.GAME);
                session.switchInboundState(() -> protocol.setInboundState(ProtocolState.GAME));
                play(session);
            }
        }
    }
}
