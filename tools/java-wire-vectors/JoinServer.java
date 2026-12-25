import io.netty.buffer.*;
import java.net.InetSocketAddress;
import java.util.*;
import net.kyori.adventure.key.Key;
import net.kyori.adventure.text.Component;
import org.geysermc.mcprotocollib.network.Session;
import org.geysermc.mcprotocollib.network.event.server.*;
import org.geysermc.mcprotocollib.network.event.session.*;
import org.geysermc.mcprotocollib.network.packet.Packet;
import org.geysermc.mcprotocollib.network.server.NetworkServer;
import org.geysermc.mcprotocollib.protocol.*;
import org.geysermc.mcprotocollib.protocol.codec.MinecraftTypes;
import org.geysermc.mcprotocollib.protocol.data.game.chunk.*;
import org.geysermc.mcprotocollib.protocol.data.game.entity.player.*;
import org.geysermc.mcprotocollib.protocol.data.game.entity.metadata.*;
import org.geysermc.mcprotocollib.protocol.data.game.entity.metadata.type.*;
import org.geysermc.mcprotocollib.protocol.data.game.level.particle.*;
import org.geysermc.mcprotocollib.protocol.data.game.entity.type.EntityType;
import org.geysermc.mcprotocollib.protocol.data.game.item.ItemStack;
import org.geysermc.mcprotocollib.protocol.data.game.level.*;
import org.geysermc.mcprotocollib.protocol.data.game.level.block.*;
import org.geysermc.mcprotocollib.protocol.data.game.level.notify.*;
import org.geysermc.mcprotocollib.protocol.packet.common.clientbound.*;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.*;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.entity.*;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.entity.player.*;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.inventory.*;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.level.*;

/**
 * A server of MCProtocolLib on this computer with every block state, every type of entity and every item, for
 * a Bedrock client that joins through the proxy, such as e2e/gophertunnel-probe.
 *
 * Usage, like Vectors.java:
 *   java -cp out:LIB JoinServer PORT STATES ITEMS
 *
 * STATES is the length of the list in resources/mappings/blocks.nbt, ITEMS the number of items in items.json.
 */
public class JoinServer {
    static int states, items;

    public static void main(String[] args) {
        states = Integer.parseInt(args[1]);
        items = Integer.parseInt(args[2]);
        NetworkServer server = new NetworkServer(new InetSocketAddress("127.0.0.1", Integer.parseInt(args[0])), MinecraftProtocol::new);
        server.setGlobalFlag(MinecraftConstants.ENCRYPT_CONNECTION, false);
        server.setGlobalFlag(MinecraftConstants.SHOULD_AUTHENTICATE, false);
        server.setGlobalFlag(MinecraftConstants.SERVER_COMPRESSION_THRESHOLD, 256);
        server.setGlobalFlag(MinecraftConstants.SERVER_LOGIN_HANDLER_KEY, session -> {
            try { play(session); } catch (Throwable e) { e.printStackTrace(System.out); }
        });
        server.addListener(new ServerAdapter() {
            @Override public void sessionAdded(SessionAddedEvent event) {
                event.getSession().addListener(new SessionAdapter() {
                    final Set<String> seen = new HashSet<>();
                    @Override public void packetReceived(Session session, Packet packet) {
                        if (seen.add(packet.getClass().getSimpleName())) System.out.println("received " + packet);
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

    static void play(Session session) {
        Key world = Key.key("minecraft:overworld");
        session.send(new ClientboundLoginPacket(1, false, new Key[]{world}, 20, 4, 4, false, true, false,
            new PlayerSpawnInfo(0, world, GameMode.CREATIVE, GameMode.CREATIVE, false, null, 0, 63), false, false));
        session.send(new ClientboundPlayerPositionPacket(1, 8, 70, 8, 0, 0, 0, 0, 0));
        session.send(new ClientboundGameEventPacket(GameEvent.LEVEL_CHUNKS_LOAD_START, null));
        session.send(new ClientboundSetChunkCacheCenterPacket(0, 0));
        int state = 0;
        for (int x = -4; x <= 4; x++) {
            for (int z = -4; z <= 4; z++) {
                ByteBuf data = Unpooled.buffer();
                for (int i = 0; i < 24; i++) {
                    ChunkSection section = new ChunkSection(i < 8 ? 1 : 0, states, 0, 64);
                    // Above the ground: every state of every block, one chunk after the other
                    for (int b = 0; i == 9 && b < 4096 && state < states; b++) {
                        section.setBlock(b & 15, b >> 8, b >> 4 & 15, state++);
                    }
                    MinecraftTypes.writeChunkSection(data, section);
                }
                byte[] bytes = new byte[data.readableBytes()];
                data.readBytes(bytes);
                BitSet none = new BitSet();
                session.send(new ClientboundLevelChunkWithLightPacket(x, z, bytes, new EnumMap<>(HeightmapTypes.class), new BlockEntityInfo[0],
                    new LightUpdateData(none, none, none, none, List.of(), List.of())));
            }
        }
        System.out.println("sent " + state + " block states");
        int id = 100, frame = 0;
        for (EntityType type : EntityType.values()) {
            if (type == EntityType.PLAYER) continue;
            if (type == EntityType.ITEM_FRAME) frame = id;
            session.send(new ClientboundAddEntityPacket(id++, UUID.randomUUID(), type, id % 30, 72, 5, 0, 0, 0));
        }
        System.out.println("sent " + (id - 100) + " entities");
        session.send(new ClientboundSetEntityDataPacket(frame, new EntityMetadata[]{
            new ObjectEntityMetadata<>(9, MetadataTypes.ITEM_STACK, new ItemStack(500)), new IntEntityMetadata(10, MetadataTypes.INT, 3)}));
        String data = " BLOCK BLOCK_MARKER FALLING_DUST DUST_PILLAR BLOCK_CRUMBLE DUST DUST_COLOR_TRANSITION EFFECT ENTITY_EFFECT INSTANT_EFFECT FLASH TINTED_LEAVES ITEM VIBRATION SCULK_CHARGE SHRIEK DRAGON_BREATH TRAIL GEYSER GEYSER_BASE GEYSER_PLUME GEYSER_POOF ";
        for (ParticleType type : ParticleType.values()) {
            if (data.contains(" " + type + " ")) continue;
            session.send(new ClientboundLevelParticlesPacket(new Particle(type, null), false, false, 8, 71, 8, 1, 1, 1, 0, 0, 0, 2, ClientboundLevelParticlesPacket.RandomizationType.DEFAULT));
        }
        for (int first = 1; first < items; first += 27) {
            ItemStack[] content = new ItemStack[46];
            for (int i = 0; i < 27 && first + i < items; i++) content[9 + i] = new ItemStack(first + i);
            session.send(new ClientboundContainerSetContentPacket(0, first, content, null));
        }
        for (int block = 1; block < states; block += 97) {
            session.send(new ClientboundBlockUpdatePacket(new BlockChangeEntry(org.cloudburstmc.math.vector.Vector3i.from(3, 90, 3), block)));
        }
        session.send(new ClientboundSystemChatPacket(Component.text("everything was sent"), false));
    }
}
