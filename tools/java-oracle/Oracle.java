import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.buffer.Unpooled;
import io.netty.channel.embedded.EmbeddedChannel;
import java.io.PrintWriter;
import java.lang.reflect.Field;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.UUID;
import java.util.function.Function;
import net.kyori.adventure.key.Key;
import org.cloudburstmc.protocol.bedrock.packet.InventoryTransactionPacket;
import org.cloudburstmc.protocol.bedrock.data.inventory.transaction.ItemUseTransaction;
import org.cloudburstmc.protocol.bedrock.data.inventory.transaction.InventoryTransactionType;
import org.cloudburstmc.protocol.bedrock.data.PlayerBlockActionData;
import org.cloudburstmc.protocol.bedrock.data.PlayerActionType;
import org.geysermc.geyser.level.block.type.BlockState;
import org.cloudburstmc.math.vector.Vector3i;
import org.geysermc.mcprotocollib.protocol.data.game.chunk.DataPalette;
import org.geysermc.mcprotocollib.protocol.data.game.chunk.ChunkSection;
import org.geysermc.mcprotocollib.protocol.data.game.level.block.BlockChangeEntry;
import org.geysermc.mcprotocollib.protocol.data.game.level.block.BlockEntityType;
import org.geysermc.mcprotocollib.protocol.data.game.level.block.BlockEntityInfo;
import org.geysermc.mcprotocollib.protocol.data.game.level.LightUpdateData;
import org.geysermc.mcprotocollib.protocol.data.game.entity.player.PlayerSpawnInfo;
import org.geysermc.mcprotocollib.protocol.data.game.entity.player.GameMode;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.inventory.ClientboundSetPlayerInventoryPacket;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.ClientboundRespawnPacket;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.ClientboundLoginPacket;
import net.kyori.adventure.text.Component;
import org.cloudburstmc.nbt.NbtList;
import org.cloudburstmc.nbt.NbtMap;
import org.cloudburstmc.nbt.NbtType;
import org.cloudburstmc.protocol.bedrock.BedrockServerSession;
import org.cloudburstmc.protocol.bedrock.codec.BedrockCodec;
import org.cloudburstmc.protocol.bedrock.codec.BedrockPacketDefinition;
import org.cloudburstmc.protocol.bedrock.data.ClientPlayMode;
import org.cloudburstmc.protocol.bedrock.data.InputInteractionModel;
import org.cloudburstmc.protocol.bedrock.data.InputMode;
import org.cloudburstmc.protocol.bedrock.data.PlayerAuthInputData;
import org.cloudburstmc.protocol.bedrock.data.inventory.ContainerSlotType;
import org.cloudburstmc.protocol.bedrock.data.inventory.FullContainerName;
import org.cloudburstmc.protocol.bedrock.data.inventory.ItemData;
import org.cloudburstmc.protocol.bedrock.data.inventory.itemstack.request.ItemStackRequest;
import org.cloudburstmc.protocol.bedrock.data.inventory.itemstack.request.ItemStackRequestSlotData;
import org.cloudburstmc.protocol.bedrock.data.inventory.itemstack.request.action.*;
import org.cloudburstmc.protocol.bedrock.netty.codec.packet.BedrockPacketCodec_v3;
import org.cloudburstmc.protocol.bedrock.packet.BedrockPacket;
import org.cloudburstmc.protocol.bedrock.packet.BedrockPacketHandler;
import org.cloudburstmc.protocol.bedrock.packet.InteractPacket;
import org.cloudburstmc.protocol.bedrock.packet.ItemStackRequestPacket;
import org.cloudburstmc.protocol.bedrock.packet.NetworkStackLatencyPacket;
import org.cloudburstmc.protocol.bedrock.packet.PlayerAuthInputPacket;
import org.cloudburstmc.protocol.bedrock.packet.SetLocalPlayerAsInitializedPacket;
import org.cloudburstmc.math.vector.Vector2f;
import org.cloudburstmc.math.vector.Vector3d;
import org.cloudburstmc.math.vector.Vector3f;
import org.geysermc.geyser.GeyserImpl;
import org.geysermc.geyser.api.event.lifecycle.GeyserDefineCustomBlocksEvent;
import org.geysermc.geyser.api.event.lifecycle.GeyserDefineCustomItemsEvent;
import org.geysermc.geyser.entity.GeyserEntityType;
import org.geysermc.geyser.entity.VanillaEntities;
import org.geysermc.geyser.impl.camera.CameraDefinitions;
import org.geysermc.geyser.platform.standalone.GeyserStandaloneLogger;
import org.geysermc.geyser.item.Items;
import org.geysermc.geyser.network.bedrock.GameProtocol;
import org.geysermc.geyser.network.bedrock.GeyserBedrockPeer;
import org.geysermc.geyser.platform.standalone.GeyserStandaloneBootstrap;
import org.geysermc.geyser.configuration.GeyserRemoteConfig;
import org.geysermc.erosion.packet.Packets;
import org.geysermc.geyser.level.physics.BoundingBox;
import org.geysermc.geyser.registry.BlockRegistries;
import org.geysermc.geyser.registry.Registries;
import org.geysermc.geyser.registry.java.BuiltInJavaRegistries;
import org.geysermc.geyser.registry.java.JavaRegistries;
import org.geysermc.geyser.registry.type.ItemMapping;
import org.geysermc.geyser.session.DownstreamSession;
import org.geysermc.geyser.session.GeyserSession;
import org.geysermc.geyser.session.cache.registry.JavaRegistryTagCache;
import org.geysermc.geyser.text.GeyserLocale;
import org.geysermc.geyser.translator.inventory.InventoryTranslator;
import org.geysermc.geyser.translator.item.ItemTranslator;
import org.geysermc.geyser.translator.text.MessageTranslator;
import org.geysermc.mcprotocollib.network.codec.PacketDefinition;
import org.geysermc.mcprotocollib.network.packet.Packet;
import org.geysermc.mcprotocollib.network.packet.PacketRegistry;
import org.geysermc.mcprotocollib.network.session.ClientNetworkSession;
import org.geysermc.mcprotocollib.protocol.MinecraftProtocol;
import org.geysermc.mcprotocollib.protocol.codec.MinecraftCodec;
import org.geysermc.mcprotocollib.protocol.data.ProtocolState;
import org.geysermc.mcprotocollib.protocol.data.game.entity.EntityEvent;
import org.geysermc.mcprotocollib.protocol.data.game.entity.metadata.EntityMetadata;
import org.geysermc.mcprotocollib.protocol.data.game.entity.metadata.MetadataType;
import org.geysermc.mcprotocollib.protocol.data.game.entity.object.*;
import org.geysermc.mcprotocollib.protocol.data.game.entity.type.EntityType;
import org.geysermc.mcprotocollib.protocol.data.game.level.event.LevelEventType;
import org.geysermc.mcprotocollib.protocol.data.game.level.particle.*;
import org.geysermc.mcprotocollib.protocol.data.game.level.sound.BuiltinSound;
import org.geysermc.mcprotocollib.protocol.data.game.level.sound.SoundCategory;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.entity.*;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.entity.player.ClientboundPlayerPositionPacket;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.inventory.ClientboundContainerSetContentPacket;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.level.*;
import org.geysermc.mcprotocollib.protocol.codec.MinecraftTypes;
import org.geysermc.mcprotocollib.protocol.data.game.RegistryEntry;
import org.geysermc.mcprotocollib.protocol.data.game.inventory.ContainerType;
import org.geysermc.mcprotocollib.protocol.data.game.item.ItemStack;
import org.geysermc.mcprotocollib.protocol.data.game.item.component.*;
import org.geysermc.mcprotocollib.protocol.packet.configuration.clientbound.ClientboundRegistryDataPacket;

/**
 * Asks the classes of the Java Geyser themselves: what do they make of this value?
 *
 * Nothing is started and nothing is downloaded: there is no server and no network, only the registries and one
 * session per Bedrock version, whose packets are kept. Each file has one question and its answer per line. What goes
 * in is in the bytes of MCProtocolLib, so that our side reads it with its own reader.
 */
public class Oracle {
    /** How many times the usual number of random questions */
    static final int MANY = Integer.getInteger("many", 1);
    static Path directory;
    static String jar;
    static final StringBuilder NOTES = new StringBuilder();

    public static void main(String[] args) throws Exception {
        jar = args[0];
        directory = Path.of(args[1]);
        List<String> only = Arrays.asList(args).subList(2, args.length);
        Vectors.load(Path.of(args[0]));
        start();
        registries();
        Covered.begin();
        if (wanted(only, "texts")) texts();
        if (wanted(only, "items")) items();
        if (wanted(only, "entities")) entities();
        if (wanted(only, "packets")) packets();
        if (wanted(only, "client")) client();
        if (wanted(only, "world")) world();
        if (wanted(only, "effects")) effects();
        if (wanted(only, "blocks")) blocks();
        if (wanted(only, "slots")) slots();
        Covered.write(directory.resolve(String.join("-", only) + ".covered"));
        System.out.print(NOTES);
        System.exit(0);
    }

    static boolean wanted(List<String> only, String name) {
        return only.isEmpty() || only.contains(name);
    }

    static void start() throws Exception {
        var bootstrap = new GeyserStandaloneBootstrap();
        GeyserLocale.init(bootstrap);
        Field config = GeyserStandaloneBootstrap.class.getDeclaredField("geyserConfig");
        config.setAccessible(true);
        config.set(bootstrap, bootstrap.loadConfig(GeyserRemoteConfig.class));
        Field logger = GeyserStandaloneBootstrap.class.getDeclaredField("geyserLogger");
        logger.setAccessible(true);
        logger.set(bootstrap, new GeyserStandaloneLogger() {
            @Override public void error(String message, Throwable error) {
                StackTraceElement[] trace = error.getStackTrace();
                FAILURES.add(error.getClass().getSimpleName() + (trace.length == 0 ? "" : " at " + trace[0]));
            }
        });
        // What `GeyserImpl.initialize` does, without everything that needs a network
        GeyserImpl geyser = GeyserImpl.load(bootstrap);
        // Without Geyser's own custom blocks and items: the tests of Rust share their registries, and don't have them
        Registries.load();
        MessageTranslator.init();
        // Java gives each item of the newest version a name by mistake: `JavaItemRemapper.identity` returns the item, and
        // `isJavaOnly` asks if there is one. We don't, and all other differences would hide behind it. These have to:
        var named = Set.of(Items.SPECTRAL_ARROW, Items.TIPPED_ARROW, Items.KNOWLEDGE_BOOK, Items.DEBUG_STICK);
        Field translation = ItemMapping.class.getDeclaredField("translationString");
        translation.setAccessible(true);
        for (ItemMapping mapping : Registries.ITEMS.forVersion(GameProtocol.DEFAULT_BEDROCK_PROTOCOL).getItems()) {
            if (!named.contains(mapping.getJavaItem())) translation.set(mapping, null);
        }
        Registries.WAYPOINT_STYLE_MAPPINGS.load();
        Packets.initGeyser();
    }

    /** The registries that a server sends, in this order and all as they are built in */
    static final Map<String, List<RegistryEntry>> REGISTRIES = new TreeMap<>();

    static void registries() throws Exception {
        NbtMap codec = MinecraftProtocol.loadNetworkCodec();
        try (PrintWriter out = file("registries")) {
            for (String key : codec.keySet().stream().sorted().toList()) {
                List<RegistryEntry> entries = new ArrayList<>();
                codec.getCompound(key).getList("value", NbtType.COMPOUND).stream().map(it -> it.getString("name")).sorted()
                    .forEach(name -> entries.add(new RegistryEntry(Key.key(name), null)));
                REGISTRIES.put(key, entries);
                line(out, key, String.join(" ", entries.stream().map(it -> it.getId().asString()).toList()));
            }
        }
    }

    /** A session that is in the game, with what it sent */
    static GeyserSession session(BedrockCodec codec, List<BedrockPacket> sent) throws Exception {
        // Its event loop runs in this thread, so everything happens at once
        var channel = new EmbeddedChannel(new BedrockPacketCodec_v3());
        var peer = new GeyserBedrockPeer(channel, (it, id) -> null);
        var upstream = new BedrockServerSession(peer, 0) {
            @Override public void sendPacket(BedrockPacket packet) { sent.add(packet); }
            @Override public void sendPacketImmediately(BedrockPacket packet) { sent.add(packet); }
        };
        upstream.setCodec(codec);
        var session = new GeyserSession(GeyserImpl.getInstance(), upstream, channel.eventLoop());
        session.setBlockMappings(BlockRegistries.BLOCKS.forVersion(codec.getProtocolVersion()));
        session.setItemMappings(Registries.ITEMS.forVersion(codec.getProtocolVersion()));
        var registries = (JavaRegistryTagCache) session.javaRegistries();
        REGISTRIES.forEach((key, entries) -> registries.loadRegistryData(new ClientboundRegistryDataPacket(Key.key(key), entries)));
        registries.freeze();
        session.getComponentCache().resolveComponents();
        var helper = session.getUpstream().getCodecHelper();
        helper.setItemDefinitions(session.getItemMappings());
        helper.setBlockDefinitions(session.getBlockMappings());
        helper.setCameraPresetDefinitions(CameraDefinitions.CAMERA_DEFINITIONS);
        return session;
    }

    /**
     * A session that gets packets of the Java server, one after the other. The file has them with what the session
     * sends to Bedrock because of each. Both are in the bytes of the wire.
     */
    static final class Scene implements AutoCloseable {
        static final PacketRegistry GAME = MinecraftCodec.CODEC.getCodec(ProtocolState.GAME);
        /** Often enough that a random number is another one at least once */
        static final int TIMES = 4;

        /** `>` and `<` are the packets of the Java server and to Bedrock, `^` and `v` those of the client and to the Java server */
        record Step(String way, int id, String name, String bytes, List<List<Sent>> answers) { }
        /** Without a packet if something failed */
        record Sent(String way, int id, String name, String bytes) { }

        final PrintWriter out;
        final String name;
        final int version;
        final List<Step> steps = new ArrayList<>();
        Player player;

        Scene(PrintWriter out, String name, int version) throws Exception {
            this.out = out;
            this.name = name;
            this.version = version;
            player = new Player(name, version);
        }

        void receive(Packet packet) {
            ByteBuf bytes = Unpooled.buffer();
            int id = GAME.getClientboundId(packet);
            ((PacketDefinition<Packet>) GAME.getClientboundDefinition(id)).getSerializer().serialize(bytes, packet);
            receive(id, bytes);
        }

        void receive(int id, ByteBuf bytes) {
            receive(new Step(">", id, GAME.getClientboundClass(id).getSimpleName(), ByteBufUtil.hexDump(bytes), new ArrayList<>()));
        }

        /** A packet of the client */
        void receive(BedrockPacket packet) {
            var definition = player.codec.getPacketDefinition((Class<BedrockPacket>) packet.getClass());
            ByteBuf bytes = Unpooled.buffer();
            definition.getSerializer().serialize(bytes, BedrockVectors.helper(player.codec), packet);
            receive(new Step("^", definition.getId(), packet.getClass().getSimpleName(), ByteBufUtil.hexDump(bytes), new ArrayList<>()));
        }

        private void receive(Step step) {
            step.answers.add(player.receive(step));
            steps.add(step);
        }

        /** Does all of it again a few times: Geyser has random numbers in some packets, such as the pitch of sounds */
        @Override public void close() throws Exception {
            for (int time = 1; time < TIMES; time++) {
                player = new Player(name, version);
                for (Step step : steps) step.answers.add(player.receive(step));
            }
            line(out, "scene", String.valueOf(version), name);
            for (Step step : steps) {
                line(out, step.way, String.valueOf(step.id), step.name, step.bytes);
                var kinds = step.answers.stream().map(it -> it.stream().map(sent -> sent.way + sent.id).toList()).distinct().count();
                if (kinds > 1) {
                    line(out, "!", "-1", "random", "");
                    continue;
                }
                for (int i = 0; i < step.answers.getFirst().size(); i++) {
                    int at = i;
                    Sent sent = step.answers.getFirst().get(i);
                    line(out, sent.way, String.valueOf(sent.id), sent.name, common(sent.name, step.answers.stream().map(it -> it.get(at).bytes).toList()));
                }
            }
        }

        static final Set<String> LARGE = new java.util.HashSet<>();

        /** The bytes, with dots for each number that isn't always the same */
        static String common(String name, List<String> all) {
            String first = all.getFirst();
            if (all.stream().anyMatch(it -> it.length() != first.length())) return "?";
            StringBuilder common = new StringBuilder(first);
            // Such as all items at each login. Once is enough, and keeps the file small.
            if (first.length() > 20_000 && !LARGE.add(first)) return "?";
            // Chat has the time, whose first bytes are another one only days later
            int before = name.startsWith("ServerboundChat") ? 12 : 6;
            for (int at = 0; at < first.length(); at++) {
                int here = at;
                if (all.stream().allMatch(it -> it.charAt(here) == first.charAt(here))) continue;
                // A float has four bytes, and some of them may be the same by accident
                for (int near = Math.max(0, at / 2 * 2 - before); near < Math.min(first.length(), at / 2 * 2 + 8); near++) common.setCharAt(near, '.');
            }
            return common.toString();
        }

        /** The hash of an item, which is another one after each start of Java: "GeyserHash" and an int */
        static String withoutHash(String bytes) {
            return bytes.replaceAll("(?<=47657973657248617368)[0-9a-f]{8}", "00000000");
        }
    }

    /** Somebody who gets the packets */
    static final class Player {
        final BedrockCodec codec;
        final GeyserSession session;
        final List<Scene.Sent> sent = new ArrayList<>();
        final BedrockPacketHandler client;
        int received = PLAYERS.incrementAndGet() % Scene.TIMES << 20;

        Player(String name, int version) throws Exception {
            codec = GameProtocol.getBedrockCodec(version);
            session = session(codec, new java.util.AbstractList<>() {
                @Override public boolean add(BedrockPacket packet) { return write(packet); }
                @Override public BedrockPacket get(int index) { throw new IndexOutOfBoundsException(); }
                @Override public int size() { return 0; }
            });
            session.setSpawned(!name.startsWith("world"));
            // The others begin after the login
            if (session.isSpawned()) {
                session.setDimensionType(JavaRegistries.DIMENSION_TYPE.getOrThrow(session.javaRegistries(), 0));
                session.getPlayerEntity().setEntityId(77);
            }
            var protocol = new MinecraftProtocol("Steve");
            protocol.setInboundState(ProtocolState.GAME);
            protocol.setOutboundState(ProtocolState.GAME);
            set(session, "protocol", protocol);
            set(session, "loggedIn", true);
            var channel = session.getUpstream().getSession().getPeer().getChannel();
            set(session, "downstream", new DownstreamSession(session, new ClientNetworkSession(new InetSocketAddress("127.0.0.1", 1), protocol, Runnable::run, null, null) {
                @Override public io.netty.channel.Channel getChannel() { return channel; }
                @Override public boolean isConnected() { return true; }
                @Override public void send(Packet packet, Runnable afterwards) { write(packet); }
            }));
            var handler = Class.forName("org.geysermc.geyser.network.bedrock.UpstreamPacketHandler").getDeclaredConstructor(GeyserImpl.class, GeyserSession.class);
            handler.setAccessible(true);
            client = (BedrockPacketHandler) handler.newInstance(GeyserImpl.getInstance(), session);
        }

        static void set(GeyserSession session, String name, Object value) throws Exception {
            Field field = GeyserSession.class.getDeclaredField(name);
            field.setAccessible(true);
            field.set(session, value);
        }

        void write(Packet packet) {
            String name = packet.getClass().getSimpleName();
            try {
                ByteBuf bytes = Unpooled.buffer();
                int id = Scene.GAME.getServerboundId(packet);
                ((PacketDefinition<Packet>) Scene.GAME.getServerboundDefinition(id)).getSerializer().serialize(bytes, packet);
                sent.add(new Scene.Sent("v", id, name, ByteBufUtil.hexDump(bytes)));
            } catch (Throwable error) {
                sent.add(new Scene.Sent("!", -1, name, error.getClass().getSimpleName()));
            }
        }

        /** At once, as Java may change the packet after it is sent */
        boolean write(BedrockPacket packet) {
            var definition = codec.getPacketDefinition((Class<BedrockPacket>) packet.getClass());
            // The client has no such packet yet
            if (definition == null) return true;
            String name = packet.getClass().getSimpleName();
            try {
                ByteBuf bytes = Unpooled.buffer();
                definition.getSerializer().serialize(bytes, session.getUpstream().getCodecHelper(), packet);
                sent.add(new Scene.Sent("<", definition.getId(), name, Scene.withoutHash(ByteBufUtil.hexDump(bytes))));
            } catch (Throwable error) {
                sent.add(new Scene.Sent("!", -1, name, error.getClass().getSimpleName()));
            }
            return true;
        }

        List<Scene.Sent> receive(Scene.Step step) {
            // Java sees what it reads, not what this made up
            ByteBuf bytes = Unpooled.wrappedBuffer(ByteBufUtil.decodeHexDump(step.bytes));
            FAILURES.clear();
            sent.clear();
            // Otherwise only the first five of a session are told
            try {
                set(session, "translatorFailures", 0);
            } catch (Exception error) {
                throw new IllegalStateException(error);
            }
            randomNumbers(++received);
            // Two clicks are one if they are close together, no matter how long this computer needs in between
            if (session.getLastInteractionTime() != 0) session.setLastInteractionTime(System.currentTimeMillis());
            if (step.way.equals("^")) {
                var definition = (BedrockPacketDefinition<BedrockPacket>) codec.getPacketDefinition(step.id);
                BedrockPacket read = definition.getFactory().get();
                definition.getSerializer().deserialize(bytes, session.getUpstream().getCodecHelper(), read);
                read.handle(client);
            } else {
                Packet read = Scene.GAME.getClientboundDefinition(step.id).newInstance(bytes);
                Registries.JAVA_PACKET_TRANSLATORS.translate(read.getClass(), read, session, true);
            }
            FAILURES.forEach(failure -> sent.add(new Scene.Sent("!", -1, "throws", failure)));
            return List.copyOf(sent);
        }
    }

    static final java.util.concurrent.atomic.AtomicInteger PLAYERS = new java.util.concurrent.atomic.AtomicInteger();

    /** Lets Geyser have the same random numbers as the last time this ran */
    static void randomNumbers(long seed) {
        java.util.concurrent.ThreadLocalRandom.current();
        try {
            Field field = Thread.class.getDeclaredField("threadLocalRandomSeed");
            field.setAccessible(true);
            field.setLong(Thread.currentThread(), seed * 0x9E3779B97F4A7C15L);
        } catch (ReflectiveOperationException error) {
            throw new IllegalStateException(error);
        }
    }

    /** What translators threw. Geyser catches it, and only tells its log. */
    static final List<String> FAILURES = new ArrayList<>();

    static ClientboundAddEntityPacket spawn(int id, EntityType type) throws Exception {
        ObjectData data = switch (type) {
            case FALLING_BLOCK -> new FallingBlockData(1 + Vectors.random.nextInt(20_000), 0);
            case WARDEN -> new WardenData(Vectors.random.nextInt(2));
            case ITEM_FRAME, GLOW_ITEM_FRAME, PAINTING, LEASH_KNOT -> (ObjectData) Vectors.pick(Direction.values());
            default -> new GenericObjectData(0);
        };
        return new ClientboundAddEntityPacket(id, new UUID(0, id), type, data, 1.5, 64, -3.25, Vector3d.from(0.1, 0, -0.5), 90, 45, 30);
    }

    /** Every entity with every value that it understands */
    static void entities() throws Exception {
        try (PrintWriter out = file("entities")) {
            for (int version : new int[] {GameProtocol.DEFAULT_BEDROCK_PROTOCOL, GameProtocol.SUPPORTED_BEDROCK_PROTOCOLS.getInt(0)}) {
                for (EntityType type : EntityType.values()) {
                    var definition = GeyserEntityType.of(type).definition();
                    if (definition.isEmpty() || type == EntityType.PLAYER) continue;
                    Vectors.random = Vectors.random(type.name());
                    try (Scene scene = new Scene(out, type.name(), version)) {
                    scene.receive(spawn(5, type));
                    var translators = definition.get().translators();
                    for (int index = 0; index < translators.size(); index++) {
                        var translator = translators.get(index);
                        if (translator == null) continue;
                        var kind = (MetadataType<Object>) (Object) translator.acceptedType();
                        for (int i = 0; i < 3 * MANY; i++) {
                            var value = metadata(index, kind);
                            if (value != null) scene.receive(new ClientboundSetEntityDataPacket(5, new EntityMetadata[] {value}));
                        }
                    }
                    for (int event = 0; event < 70; event++) {
                        var value = EntityEvent.from(event);
                        if (value != null) scene.receive(new ClientboundEntityEventPacket(5, value));
                    }
                    }
                }
            }
        }
    }

    /** A value that can be written and read */
    static EntityMetadata<?, ?> metadata(int index, MetadataType<Object> type) {
        for (int attempt = 0; attempt < 100; attempt++) {
            try {
                Object value = Vectors.make(Vectors.METADATA.get(type), Map.of(), 0);
                ByteBuf bytes = Unpooled.buffer();
                type.writeMetadata(bytes, value);
                var read = type.readMetadata(bytes, index);
                if (!bytes.isReadable()) return read;
            } catch (Throwable ignored) {
                // Not every random value can be written
            }
        }
        NOTES.append("no value for metadata ").append(type.getId()).append('\n');
        return null;
    }

    /** These end the session, or need more than one session to mean anything */
    static final Set<String> NOT_ALONE = Set.of("ClientboundLoginPacket", "ClientboundRespawnPacket", "ClientboundStartConfigurationPacket", "ClientboundDisconnectPacket",
        "ClientboundResourcePackPushPacket", "ClientboundTransferPacket", "ClientboundLowDiskSpaceWarningPacket", "ClientboundDelimiterPacket", "ClientboundBundlePacket", "ClientboundLevelChunkWithLightPacket");

    /** Every packet of the game with random values, next to a few entities */
    static void packets() throws Exception {
        Field field = PacketRegistry.class.getDeclaredField("clientbound");
        field.setAccessible(true);
        var definitions = new TreeMap<>((Map<Integer, PacketDefinition<?>>) field.get(Scene.GAME));
        try (PrintWriter out = file("packets")) {
            for (var definition : definitions.values()) {
                Class<?> type = definition.getPacketClass();
                if (NOT_ALONE.contains(type.getSimpleName())) continue;
                Vectors.random = Vectors.random(type.getSimpleName());
                try (Scene scene = new Scene(out, type.getSimpleName(), GameProtocol.DEFAULT_BEDROCK_PROTOCOL)) {
                int id = 1;
                for (EntityType entity : List.of(EntityType.COW, EntityType.ZOMBIE, EntityType.ARMOR_STAND)) scene.receive(spawn(id++, entity));
                int made = 0;
                for (int attempt = 0; attempt < 400 * MANY && made < 25 * MANY; attempt++) {
                    Packet packet;
                    try {
                        packet = (Packet) Vectors.construct(type, Map.of(), 0);
                        for (Field it : type.getDeclaredFields()) {
                            if (!it.getName().equals("entityId") || it.getType() != int.class) continue;
                            it.setAccessible(true);
                            it.setInt(packet, 1 + Vectors.random.nextInt(3));
                        }
                        ByteBuf bytes = Unpooled.buffer();
                        var any = (PacketDefinition<Packet>) definition;
                        any.getSerializer().serialize(bytes, packet);
                        if (bytes.readableBytes() > 1000) continue;
                        any.newInstance(bytes);
                        if (bytes.isReadable()) continue;
                    } catch (Throwable ignored) {
                        continue;
                    }
                    made++;
                    scene.receive(packet);
                }
                if (made == 0) NOTES.append("no packet of ").append(type.getSimpleName()).append('\n');
                }
            }
        }
    }

    /** Every packet that the client may send, with random values, and somebody who walks around */
    static void client() throws Exception {
        BedrockVectors.load(Path.of(jar));
        var types = new TreeMap<String, Class<?>>();
        for (Class<?> type : Registries.BEDROCK_PACKET_TRANSLATORS.get().keySet()) types.put(type.getSimpleName(), type);
        try (PrintWriter out = file("client")) {
            for (int version : GameProtocol.SUPPORTED_BEDROCK_PROTOCOLS) {
                for (Class<?> type : types.values()) {
                    try (Scene scene = clientScene(out, type.getSimpleName(), version)) {
                        for (int made = 0, attempt = 0; attempt < 400 * MANY && made < 25 * MANY; attempt++) {
                            BedrockPacket packet = (BedrockPacket) type.getConstructor().newInstance();
                            try {
                                BedrockVectors.fill(packet, 0);
                                for (Field it : type.getDeclaredFields()) {
                                    if (!it.getName().equals("runtimeEntityId")) continue;
                                    it.setAccessible(true);
                                    it.setLong(packet, 1 + BedrockVectors.random.nextInt(6));
                                }
                                scene.receive(packet);
                                made++;
                            } catch (Throwable ignored) {
                                // Not every random value can be written, and Java reads only what a client may send
                            }
                        }
                    }
                }
                try (Scene scene = clientScene(out, "inventory", version)) { clicks(scene); }
                try (Scene scene = clientScene(out, "walk", version)) {
                    float x = 0.5f, y = 64 + VanillaEntities.PLAYER_ENTITY_OFFSET, z = 0.5f;
                    for (int tick = 0; tick < 200 * MANY; tick++) {
                        x += BedrockVectors.random.nextInt(-3, 4) / 16f;
                        y += BedrockVectors.random.nextInt(-2, 3) / 8f;
                        z += BedrockVectors.random.nextInt(-3, 4) / 16f;
                        PlayerAuthInputPacket packet = at(x, y, z);
                        packet.setRotation(Vector3f.from(BedrockVectors.random.nextInt(-90, 91), BedrockVectors.random.nextInt(-180, 181), BedrockVectors.random.nextInt(-180, 181)));
                        packet.setDelta(Vector3f.from(0, BedrockVectors.random.nextInt(-2, 3) / 8f, 0));
                        packet.setMotion(Vector2f.from(BedrockVectors.random.nextInt(-1, 2), BedrockVectors.random.nextInt(-1, 2)));
                        packet.setTick(tick);
                        for (PlayerAuthInputData input : PlayerAuthInputData.values()) {
                            // These come with more data
                            if (input.name().startsWith("PERFORM_") || input == PlayerAuthInputData.IN_CLIENT_PREDICTED_IN_VEHICLE) continue;
                            if (BedrockVectors.random.nextInt(12) == 0) packet.getInputData().add(input);
                        }
                        scene.receive(packet);
                    }
                }
            }
        }
    }

    /** Somebody moves the items of the own inventory around, as the client does it */
    static void clicks(Scene scene) throws Exception {
        var random = Vectors.random;
        InteractPacket open = new InteractPacket();
        open.setAction(InteractPacket.Action.OPEN_INVENTORY);
        open.setRuntimeEntityId(scene.player.session.getPlayerEntity().geyserId());
        scene.receive(open);
        List<ContainerSlotType> containers = List.of(ContainerSlotType.HOTBAR_AND_INVENTORY, ContainerSlotType.HOTBAR_AND_INVENTORY, ContainerSlotType.HOTBAR_AND_INVENTORY,
            ContainerSlotType.CURSOR, ContainerSlotType.CURSOR, ContainerSlotType.ARMOR, ContainerSlotType.OFFHAND, ContainerSlotType.CRAFTING_INPUT);
        for (int request = 0; request < 400 * MANY; request++) {
            var inventory = scene.player.session.getPlayerInventory();
            if (request % 50 == 0) {
                // The server knows better, and there are new items to move
                ItemStack[] items = new ItemStack[46];
                for (int slot = 0; slot < items.length; slot++) {
                    // A few kinds, so that some can be put together
                    int item = new int[] {1, 1, 2, 35, 900, 1000}[random.nextInt(6)];
                    boolean armor = slot >= 5 && slot < 9;
                    items[slot] = slot < 5 || armor || random.nextInt(3) == 0 ? null : new ItemStack(item, 1 + random.nextInt(BuiltInJavaRegistries.ITEM.getOrThrow(item).defaultMaxStackSize()), new DataComponents(new java.util.HashMap<>()));
                }
                scene.receive(new ClientboundContainerSetContentPacket(0, request, items, null));
            }
            var slots = new ItemStackRequestSlotData[2];
            int count = 0;
            for (int i = 0; i < 2; i++) {
                ContainerSlotType container = containers.get(random.nextInt(containers.size()));
                int slot = switch (container) {
                    case ARMOR -> random.nextInt(4);
                    case OFFHAND -> 1;
                    case CRAFTING_INPUT -> 28 + random.nextInt(4);
                    case CURSOR -> 0;
                    default -> random.nextInt(36);
                };
                var data = new ItemStackRequestSlotData(container, slot, 0, new FullContainerName(container, null));
                var item = container == ContainerSlotType.CURSOR ? inventory.getCursor() : inventory.getItem(InventoryTranslator.PLAYER_INVENTORY_TRANSLATOR.bedrockSlotToJava(data));
                // Nobody takes something from an empty slot
                if (i == 0 && item.isEmpty() && random.nextInt(20) > 0) {
                    i--;
                    continue;
                }
                if (i == 0) count = random.nextInt(3) == 0 ? 1 + random.nextInt(Math.max(1, item.getAmount())) : Math.max(1, item.getAmount());
                slots[i] = new ItemStackRequestSlotData(container, slot, item.isEmpty() ? 0 : item.getNetId(), new FullContainerName(container, null));
            }
            ItemStackRequestAction action = switch (random.nextInt(8)) {
                case 0 -> new DropAction(count, slots[0], random.nextBoolean());
                case 1, 2 -> new SwapAction(slots[0], slots[1]);
                case 3, 4 -> new TakeAction(count, slots[0], slots[1]);
                default -> new PlaceAction(count, slots[0], slots[1]);
            };
            ItemStackRequestPacket packet = new ItemStackRequestPacket();
            packet.getRequests().add(new ItemStackRequest(-1 - 2 * request, new ItemStackRequestAction[] {action}, new String[0]));
            scene.receive(packet);
        }
    }

    /** From the login on, with chunks that have blocks */
    static void world() throws Exception {
        int[] versions = {GameProtocol.DEFAULT_BEDROCK_PROTOCOL, GameProtocol.SUPPORTED_BEDROCK_PROTOCOLS.getInt(0)};
        int states = BlockRegistries.BLOCK_STATES.get().size();
        try (PrintWriter out = file("world")) {
            for (int version : versions) {
                Vectors.random = Vectors.random("world");
                BedrockVectors.random = Vectors.random;
                var random = Vectors.random;
                try (Scene scene = new Scene(out, "world login", version)) {
                    enter(scene);
                    for (int dimension : new int[] {3, 2, 0, 1, 0}) {
                        scene.receive(new ClientboundRespawnPacket(spawnInfo(dimension, GameMode.values()[random.nextInt(4)]), random.nextBoolean(), random.nextBoolean()));
                        scene.receive(new ClientboundPlayerPositionPacket(2, 0.5, 64, 0.5, 0, 0, 0, 0, 0));
                    }
                }
                try (Scene scene = new Scene(out, "world states", version)) {
                    enter(scene);
                    // Two sections next to each other have a piece of all states each. The others are air.
                    for (int first = 0, x = 3; first < states; first += 2 * 4096, x++) {
                        int from = first;
                        scene.receive(chunk(x, 0, (at, y) -> y < 0 || y >= 32 || from + y * 256 + at >= states ? 0 : from + y * 256 + at));
                    }
                }
                try (Scene scene = new Scene(out, "world block entities", version)) {
                    enter(scene);
                    var position = Vector3i.from(2, 65, 2);
                    for (int state = 0; state < states; state++) {
                        var type = BlockState.of(state).block().blockEntityType();
                        // Skulls would look up who it is, and there are many states that make no difference
                        if (type == null || type == BlockEntityType.SKULL || BlockState.of(state).block().javaId() != state && random.nextInt(12) > 0) continue;
                        scene.receive(new ClientboundBlockUpdatePacket(new BlockChangeEntry(position, state)));
                        scene.receive(new ClientboundBlockEntityDataPacket(position, type, blockEntity()));
                    }
                }
                try (Scene scene = new Scene(out, "world walk", version)) {
                    enter(scene);
                    float x = 0.5f, z = 0.5f;
                    int height = 0;
                    for (int tick = 0; tick < 1200 * MANY; tick++) {
                        if (random.nextInt(3) == 0) {
                            var position = Vector3i.from((int) Math.floor(x) + random.nextInt(3) - 1, 63 + random.nextInt(3), (int) Math.floor(z) + random.nextInt(3) - 1);
                            scene.receive(new ClientboundBlockUpdatePacket(new BlockChangeEntry(position, random.nextInt(3) == 0 ? 1 : random.nextInt(states))));
                        }
                        x = Math.clamp(x + random.nextInt(-3, 4) / 16f, -14, 14);
                        z = Math.clamp(z + random.nextInt(-3, 4) / 16f, -14, 14);
                        height = Math.clamp(height + random.nextInt(-1, 2) * random.nextInt(4), 0, 24);
                        PlayerAuthInputPacket packet = at(x, 64 + height / 16f + VanillaEntities.PLAYER_ENTITY_OFFSET, z);
                        packet.setDelta(Vector3f.from(0, random.nextInt(-2, 2) / 8f, 0));
                        packet.setTick(tick);
                        for (var input : new PlayerAuthInputData[] {PlayerAuthInputData.VERTICAL_COLLISION, PlayerAuthInputData.HORIZONTAL_COLLISION, PlayerAuthInputData.START_SNEAKING, PlayerAuthInputData.STOP_SNEAKING, PlayerAuthInputData.START_JUMPING, PlayerAuthInputData.JUMPING}) {
                            if (random.nextInt(input == PlayerAuthInputData.VERTICAL_COLLISION ? 2 : 10) == 0) packet.getInputData().add(input);
                        }
                        scene.receive(packet);
                    }
                }
                try (Scene scene = new Scene(out, "world dig", version)) {
                    enter(scene);
                    var position = Vector3i.from(1, 64, 1);
                    int tick = 0, uses = 0;
                    for (int i = 0; i < 120 * MANY; i++) {
                        scene.receive(new ClientboundSetPlayerInventoryPacket(0, random.nextInt(4) == 0 ? null : vanillaItem(scene.player.session)));
                        scene.receive(new ClientboundBlockUpdatePacket(new BlockChangeEntry(position, random.nextInt(states))));
                        if (random.nextInt(2) == 0) {
                            InventoryTransactionPacket use = new InventoryTransactionPacket();
                            use.setTransactionType(InventoryTransactionType.ITEM_USE);
                            use.setActionType(random.nextInt(2));
                            use.setBlockPosition(position);
                            // Java ignores the same click twice, as long as both are close to each other in time
                            use.setBlockFace(++uses % 6);
                            use.setItemInHand(scene.player.session.getPlayerInventory().getItemInHand().getItemData(scene.player.session));
                            use.setPlayerPosition(Vector3f.from(0.5f, 64 + VanillaEntities.PLAYER_ENTITY_OFFSET, 0.5f));
                            use.setHeadPosition(use.getPlayerPosition());
                            use.setClickPosition(Vector3f.from(random.nextInt(17) / 16f, random.nextInt(17) / 16f, random.nextInt(17) / 16f));
                            use.setBlockDefinition(BedrockVectors.block());
                            use.setTriggerType(ItemUseTransaction.TriggerType.PLAYER_INPUT);
                            use.setClientInteractPrediction(ItemUseTransaction.PredictedResult.SUCCESS);
                            scene.receive(use);
                            continue;
                        }
                        int ticks = random.nextInt(12);
                        for (int at = 0; at <= ticks; at++) {
                            PlayerAuthInputPacket packet = at(0.5f, 64 + VanillaEntities.PLAYER_ENTITY_OFFSET, 0.5f);
                            packet.setTick(++tick);
                            packet.getInputData().add(PlayerAuthInputData.PERFORM_BLOCK_ACTIONS);
                            PlayerBlockActionData action = new PlayerBlockActionData();
                            action.setAction(at == 0 ? PlayerActionType.START_BREAK : at < ticks ? PlayerActionType.BLOCK_CONTINUE_DESTROY : random.nextBoolean() ? PlayerActionType.BLOCK_PREDICT_DESTROY : PlayerActionType.ABORT_BREAK);
                            action.setBlockPosition(position);
                            action.setFace(random.nextInt(6));
                            packet.getPlayerActions().add(action);
                            scene.receive(packet);
                        }
                    }
                }
            }
        }
    }

    static PlayerSpawnInfo spawnInfo(int dimension, GameMode mode) {
        // In the order of the names of `registries`
        String name = REGISTRIES.get("minecraft:dimension_type").get(dimension).getId().asString();
        return new PlayerSpawnInfo(dimension, Key.key(name), mode, mode, false, null, 0, 63);
    }

    static void enter(Scene scene) throws Exception {
        scene.receive(new ClientboundLoginPacket(77, false, new Key[] {Key.key("minecraft:overworld")}, 20, 8, 8, false, true, false, spawnInfo(0, GameMode.SURVIVAL), false, false));
        for (int x = -1; x <= 1; x++) {
            // Stone up to 63, and grass on it
            for (int z = -1; z <= 1; z++) scene.receive(chunk(x, z, (at, y) -> y < 63 ? 1 : y == 63 ? 9 : 0));
        }
        scene.receive(new ClientboundPlayerPositionPacket(1, 0.5, 64, 0.5, 0, 0, 0, 0, 0));
        arrive(scene);
    }

    interface Blocks { int at(int column, int y); }

    /** Of the overworld, which starts at -64 */
    static ClientboundLevelChunkWithLightPacket chunk(int x, int z, Blocks blocks) {
        ByteBuf bytes = Unpooled.buffer();
        int biomes = REGISTRIES.get("minecraft:worldgen/biome").size();
        for (int bottom = -64; bottom < 320; bottom += 16) {
            ChunkSection section = new ChunkSection(0, 0, DataPalette.createForBlockState(0, BlockRegistries.BLOCK_STATES.get().size()), DataPalette.createForBiome((bottom + 64) / 16 % biomes, biomes));
            for (int i = 0; i < 4096; i++) {
                int block = blocks.at(i % 256, bottom + i / 256);
                if (block != 0) section.setBlock(i % 16, i / 256, i / 16 % 16, block);
            }
            MinecraftTypes.writeChunkSection(bytes, section);
        }
        var none = new java.util.BitSet();
        return new ClientboundLevelChunkWithLightPacket(x, z, ByteBufUtil.getBytes(bytes), Map.of(), new BlockEntityInfo[0], new LightUpdateData(none, none, none, none, List.of(), List.of()));
    }

    /** Some of everything that any block entity has. Each takes only what is its own. */
    static NbtMap blockEntity() {
        var random = Vectors.random;
        var nbt = NbtMap.builder();
        java.util.function.Supplier<NbtMap> item = () -> NbtMap.builder().putString("id", List.of("minecraft:brick", "minecraft:angler_pottery_sherd", "minecraft:stick", "minecraft:diamond_sword", "minecraft:nothing", "").get(random.nextInt(6))).putInt("count", random.nextInt(65)).build();
        java.util.function.Supplier<Object> text = () -> random.nextInt(3) == 0 ? "plain \u00a7ctext" : NbtMap.builder().putString("text", "a text").putString("color", random.nextBoolean() ? "red" : "#123456").putBoolean("bold", random.nextBoolean()).build();
        var strings = Map.of("CustomName", List.of("name"), "mode", List.of("SAVE", "LOAD", "CORNER", "DATA", "x"), "mirror", List.of("NONE", "LEFT_RIGHT", "FRONT_BACK"), "rotation", List.of("NONE", "CLOCKWISE_90", "CLOCKWISE_180", "COUNTERCLOCKWISE_90"),
            "name", List.of("minecraft:house"), "joint", List.of("rollable", "aligned"), "Command", List.of("say hello"), "final_state", List.of("minecraft:air"), "target_pool", List.of("minecraft:empty"), "target", List.of("minecraft:empty"));
        for (var entry : new TreeMap<>(strings).entrySet()) if (random.nextInt(4) > 0) nbt.putString(entry.getKey(), entry.getValue().get(random.nextInt(entry.getValue().size())));
        for (String name : List.of("sizeX", "sizeY", "sizeZ", "posX", "posY", "posZ", "SuccessCount")) if (random.nextInt(4) > 0) nbt.putInt(name, random.nextInt(60) - 10);
        for (String name : List.of("MaxNearbyEntities", "RequiredPlayerRange", "SpawnCount", "MaxSpawnDelay", "Delay", "SpawnRange", "MinSpawnDelay")) if (random.nextInt(4) > 0) nbt.putShort(name, (short) random.nextInt(900));
        for (String name : List.of("conditionMet", "auto", "powered", "TrackOutput", "UpdateLastExecution", "ignoreEntities", "showboundingbox", "is_waxed")) if (random.nextInt(4) > 0) nbt.putByte(name, (byte) random.nextInt(2));
        for (String name : List.of("LastExecution", "seed", "Age")) if (random.nextInt(4) > 0) nbt.putLong(name, random.nextLong());
        nbt.putFloat("integrity", random.nextInt(5) / 4f);
        nbt.putString("primary", List.of("minecraft:speed", "minecraft:haste", "minecraft:nothing").get(random.nextInt(3)));
        nbt.putByte("hit_direction", (byte) (random.nextInt(8) - 1));
        nbt.putCompound("item", item.get());
        nbt.putCompound("ExitPortal", NbtMap.builder().putInt("X", number()).putInt("Y", 70).putInt("Z", number()).build());
        for (String side : List.of("front_text", "back_text")) {
            // All are of the same kind in a list
            List<Object> lines = new ArrayList<>();
            while (lines.size() < 4) {
                Object line = text.get();
                if (lines.isEmpty() || lines.getFirst().getClass() == line.getClass()) lines.add(line);
            }
            var one = NbtMap.builder().putString("color", List.of("black", "red", "light_blue", "x").get(random.nextInt(4))).putBoolean("has_glowing_text", random.nextBoolean());
            if (lines.getFirst() instanceof String) one.putList("messages", NbtType.STRING, lines.toArray(String[]::new));
            else one.putList("messages", NbtType.COMPOUND, lines.toArray(NbtMap[]::new));
            nbt.putCompound(side, one.build());
        }
        List<NbtMap> items = new ArrayList<>();
        for (int slot = 0; slot < 4; slot++) if (random.nextBoolean()) items.add(item.get().toBuilder().putByte("Slot", (byte) slot).build());
        nbt.putList("Items", NbtType.COMPOUND, items);
        List<NbtMap> patterns = new ArrayList<>();
        while (random.nextInt(3) > 0) patterns.add(NbtMap.builder().putString("pattern", List.of("minecraft:creeper", "minecraft:stripe_top", "minecraft:x").get(random.nextInt(3))).putString("color", List.of("red", "white", "lime").get(random.nextInt(3))).build());
        nbt.putList("patterns", NbtType.COMPOUND, patterns);
        var sherds = NbtMap.builder();
        for (String side : List.of("back", "left", "right", "front")) if (random.nextInt(3) > 0) sherds.putCompound(side, item.get());
        nbt.putCompound("sherds", sherds.build());
        NbtMap entity = NbtMap.builder().putString("id", List.of("minecraft:zombie", "minecraft:cow", "minecraft:slime", "minecraft:nothing", "").get(random.nextInt(5))).putInt("Size", random.nextInt(4)).build();
        if (random.nextInt(4) > 0) nbt.putCompound("SpawnData", NbtMap.builder().putCompound("entity", entity).build());
        if (random.nextInt(4) > 0) nbt.putCompound("spawn_data", NbtMap.builder().putCompound("entity", entity).build());
        nbt.putCompound("shared_data", NbtMap.builder().putCompound("display_item", item.get()).putFloat("connected_particles_range", 4.5f).build());
        return nbt.build();
    }

    /** The numbers of Geyser's own items change with each start */
    static ItemStack vanillaItem(GeyserSession session) {
        while (true) {
            int item = 1 + Vectors.random.nextInt(BuiltInJavaRegistries.ITEM.size() - 1);
            var stack = new ItemStack(item, 1, new DataComponents(new java.util.HashMap<>()));
            if (ItemTranslator.translateToBedrock(session, stack).getDefinition().getIdentifier().startsWith("minecraft:")) return stack;
        }
    }

    static int number() { return Vectors.random.nextInt(2000) - 1000; }

    /** With somebody who is in the world */
    static Scene clientScene(PrintWriter out, String name, int version) throws Exception {
        Vectors.random = Vectors.random(name);
        BedrockVectors.random = Vectors.random(name);
        Scene scene = new Scene(out, name, version);
        int id = 1;
        for (EntityType entity : List.of(EntityType.COW, EntityType.ZOMBIE, EntityType.ARMOR_STAND)) scene.receive(spawn(id++, entity));
        scene.receive(new ClientboundPlayerPositionPacket(1, 0.5, 64, 0.5, 0, 0, 0, 0, 0));
        arrive(scene);
        return scene;
    }

    /** The client says that it is where the server wants it */
    static void arrive(Scene scene) {
        scene.receive(new NetworkStackLatencyPacket());
        scene.receive(at(0.5f, 64 + VanillaEntities.PLAYER_ENTITY_OFFSET, 0.5f));
        SetLocalPlayerAsInitializedPacket initialized = new SetLocalPlayerAsInitializedPacket();
        initialized.setRuntimeEntityId(scene.player.session.getPlayerEntity().geyserId());
        scene.receive(initialized);
    }

    /** What the client says all the time, here from a player who only stands there */
    static PlayerAuthInputPacket at(float x, float y, float z) {
        PlayerAuthInputPacket packet = new PlayerAuthInputPacket();
        packet.setPosition(Vector3f.from(x, y, z));
        packet.setRotation(Vector3f.ZERO);
        packet.setDelta(Vector3f.ZERO);
        packet.setMotion(Vector2f.ZERO);
        packet.setAnalogMoveVector(Vector2f.ZERO);
        packet.setRawMoveVector(Vector2f.ZERO);
        packet.setInteractRotation(Vector2f.ZERO);
        packet.setCameraOrientation(Vector3f.ZERO);
        packet.setInputMode(InputMode.TOUCH);
        packet.setPlayMode(ClientPlayMode.SCREEN);
        packet.setInputInteractionModel(InputInteractionModel.TOUCH);
        return packet;
    }

    static void texts() throws Exception {
        List<Component> texts = new ArrayList<>();
        Vectors.random = Vectors.random("texts");
        for (int i = 0; i < 1000 * MANY; i++) texts.add(Vectors.rich(i % 4));
        Map<String, Function<Component, String>> questions = new java.util.LinkedHashMap<>();
        questions.put("message", it -> MessageTranslator.convertMessage(it, "en_us"));
        questions.put("raw", it -> MessageTranslator.convertMessageRaw(it, "en_us"));
        questions.put("no-color", it -> MessageTranslator.convertNoColorMessage(it, "en_us"));
        questions.put("plain", it -> MessageTranslator.convertToPlainText(it, "en_us"));
        try (PrintWriter out = file("texts")) {
            for (Component text : texts) {
                ByteBuf in = Unpooled.buffer();
                MinecraftTypes.writeComponent(in, text);
                String hex = ByteBufUtil.hexDump(in);
                Component read = MinecraftTypes.readComponent(in);
                for (var question : questions.entrySet()) line(out, question.getKey(), hex, answer(() -> quote(question.getValue().apply(read))));
            }
            // Old texts with formatting codes, also broken ones
            String[] parts = {"\u00a7a", "\u00a7l", "\u00a7r", "\u00a7x", "\u00a7", "&c", "\u00a7k", "\u00a7F", "a", " b ", "\n", "%s", "\u00a7#", "\u00a7x\u00a71\u00a72\u00a73\u00a74\u00a75\u00a76", "\u00e4", "\ue000", "\t"};
            for (int i = 0; i < 1000 * MANY; i++) {
                StringBuilder text = new StringBuilder();
                for (int n = Vectors.random.nextInt(9); n >= 0; n--) text.append(parts[Vectors.random.nextInt(parts.length)]);
                String hex = ByteBufUtil.hexDump(text.toString().getBytes(StandardCharsets.UTF_8));
                line(out, "legacy", hex, quote(MessageTranslator.convertLegacyMessage(text.toString(), "en_us")));
                line(out, "incoming", hex, quote(MessageTranslator.convertIncomingToPlainText(text.toString())));
                line(out, "lenient", hex, quote(MessageTranslator.convertToPlainTextLenient(text.toString(), "en_us")));
                line(out, "space", hex, quote(MessageTranslator.normalizeSpace(text.toString())));
                line(out, "blank", hex, String.valueOf(MessageTranslator.isJavaBlank(text.toString())));
                int width = 1 + Vectors.random.nextInt(12);
                line(out, "wrap-" + width, hex, quote(MessageTranslator.wrapLines(text.toString(), width)));
            }
        }
    }

    /** Items of every kind, and every component on some of them, for each Bedrock version */
    static void items() throws Exception {
        record Question(int item, int count, String patch) { }
        List<Question> questions = new ArrayList<>();
        int items = BuiltInJavaRegistries.ITEM.size();
        var resolved = session(GameProtocol.getBedrockCodec(GameProtocol.DEFAULT_BEDROCK_PROTOCOL), new ArrayList<>()).getComponentCache();
        for (int item = 1; item < items; item++) questions.add(new Question(item, 1 + item % 99, "0000"));
        for (var type : Vectors.COMPONENTS.keySet()) {
            Vectors.random = Vectors.random(type.getKey().asString());
            // Most components only do something on items that have them, such as a book its pages
            int[] having = java.util.stream.IntStream.range(1, items)
                .filter(it -> BuiltInJavaRegistries.ITEM.getOrThrow(it).gatherComponents(resolved, null).contains((DataComponentType<Object>) type)).toArray();
            for (int i = 0; i < 24 * MANY; i++) {
                int item = having.length > 0 && i % 2 == 0 ? having[Vectors.random.nextInt(having.length)] : 1 + Vectors.random.nextInt(items - 1);
                String patch = patch((DataComponentType<Object>) type, i % 4 == 3 ? 1 + Vectors.random.nextInt(3) : 0);
                if (patch != null) questions.add(new Question(item, 1, patch));
            }
        }
        try (PrintWriter out = file("items")) {
            for (int version : GameProtocol.SUPPORTED_BEDROCK_PROTOCOLS) {
                BedrockCodec codec = GameProtocol.getBedrockCodec(version);
                GeyserSession session = session(codec, new ArrayList<>());
                for (boolean advanced : new boolean[] {false, true}) {
                    session.setAdvancedTooltips(advanced);
                    for (int i = 0; i < questions.size(); i++) {
                        // Only the newest version gets all of them with and without the longer tooltips
                        if (advanced && i % 5 != 0) continue;
                        Question question = questions.get(i);
                        ByteBuf in = Unpooled.wrappedBuffer(ByteBufUtil.decodeHexDump(question.patch));
                        String answer = answer(() -> {
                            DataComponents patch = MinecraftTypes.readDataComponentPatch(in, false);
                            return item(ItemTranslator.translateToBedrock(session, new ItemStack(question.item, question.count, patch)));
                        });
                        line(out, String.valueOf(codec.getProtocolVersion()), advanced ? "advanced" : "normal", String.valueOf(question.item), String.valueOf(question.count), question.patch, answer);
                    }
                }
            }
        }
    }

    /** A component with a random value, together with some others */
    static String patch(DataComponentType<Object> type, int others) {
        for (int attempt = 0; attempt < 100; attempt++) {
            try {
                DataComponents components = new DataComponents(new java.util.LinkedHashMap<>());
                components.put(type, value(type));
                for (int i = 0; i < others; i++) {
                    var other = (DataComponentType<Object>) Vectors.pick(Vectors.COMPONENTS.keySet().toArray());
                    components.put(other, value(other));
                }
                ByteBuf out = Unpooled.buffer();
                MinecraftTypes.writeDataComponentPatch(out, components, false);
                String hex = ByteBufUtil.hexDump(out);
                MinecraftTypes.readDataComponentPatch(out, false);
                if (!out.isReadable() && hex.length() < 1200) return hex;
            } catch (Throwable ignored) {
                // Not every random value can be written
            }
        }
        NOTES.append("no value for ").append(type.getKey().asString()).append('\n');
        return null;
    }

    static Object value(DataComponentType<Object> type) throws Exception {
        if (type == (Object) DataComponentTypes.CUSTOM_NAME || type == (Object) DataComponentTypes.ITEM_NAME) return Vectors.rich(1);
        // Java servers refuse all others, and the damage of an item is a short
        if (type == (Object) DataComponentTypes.OMINOUS_BOTTLE_AMPLIFIER) return Vectors.random.nextInt(5);
        if (type == (Object) DataComponentTypes.LORE) return java.util.stream.IntStream.range(0, Vectors.random.nextInt(4)).mapToObj(it -> Vectors.rich(2)).toList();
        return Vectors.make(Vectors.COMPONENTS.get(type), Map.of(), 0);
    }

    static String item(ItemData item) {
        // The numbers of Geyser's own items change with each start
        String id = item.getDefinition().getIdentifier();
        if (id.startsWith("minecraft:")) id += "#" + item.getDefinition().getRuntimeId();
        return String.join(" ", id, String.valueOf(item.getCount()), String.valueOf(item.getDamage()),
            String.valueOf(item.getBlockDefinition() == null ? 0 : item.getBlockDefinition().getRuntimeId()),
            Arrays.toString(item.getCanPlace()).replace(" ", ""), Arrays.toString(item.getCanBreak()).replace(" ", ""), nbt(item.getTag()));
    }

    /** A tag as text, with sorted keys and the exact types, also that of an empty list */
    static String nbt(Object tag) {
        return switch (tag) {
            case null -> "-";
            case NbtMap map -> "{" + String.join(",", new TreeMap<>(map).entrySet().stream()
                // The same item has another hash after each start
                .map(it -> quote(it.getKey()) + ":" + (it.getKey().equals("GeyserHash") ? "hash" : nbt(it.getValue()))).toList()) + "}";
            case NbtList<?> list when list.isEmpty() -> "[]" + list.getType().getId();
            case List<?> list -> "[" + String.join(",", list.stream().map(Oracle::nbt).toList()) + "]";
            case String text -> quote(text);
            case Byte number -> number + "b";
            case Short number -> number + "s";
            case Integer number -> number + "i";
            case Long number -> number + "l";
            case Float number -> Integer.toHexString(Float.floatToRawIntBits(number)) + "f";
            case Double number -> Long.toHexString(Double.doubleToRawLongBits(number)) + "d";
            case byte[] numbers -> "B" + Arrays.toString(numbers).replace(" ", "");
            case int[] numbers -> "I" + Arrays.toString(numbers).replace(" ", "");
            case long[] numbers -> "L" + Arrays.toString(numbers).replace(" ", "");
            default -> throw new IllegalArgumentException(tag.getClass().toString());
        };
    }

    /** Java refuses some values with an exception. That is no answer to compare with, but good to know. */
    static String answer(java.util.concurrent.Callable<String> question) {
        try {
            return question.call();
        } catch (Throwable error) {
            return "throws " + error.getClass().getSimpleName() + (error.getStackTrace().length == 0 ? "" : " at " + error.getStackTrace()[0]);
        }
    }

/** All sounds, particles and events of the level */
    static void effects() throws Exception {
        try (PrintWriter out = file("effects")) {
            for (int version : new int[] {GameProtocol.DEFAULT_BEDROCK_PROTOCOL, GameProtocol.SUPPORTED_BEDROCK_PROTOCOLS.getInt(0)}) {
                Vectors.random = Vectors.random("effects");
                try (Scene scene = new Scene(out, "sounds", version)) {
                    for (var sound : BuiltinSound.values()) scene.receive(new ClientboundSoundPacket(sound, SoundCategory.BLOCK, 1.5, 64, -3.25, 0.75f, 1.25f, 7));
                }
                try (Scene scene = new Scene(out, "particles", version)) {
                    for (var type : ParticleType.values()) {
                        for (int i = 0; i < 3 * MANY; i++) {
                            Object particle = made(() -> new Particle(type, particleData(type)), it -> {
                                ByteBuf bytes = Unpooled.buffer();
                                MinecraftTypes.writeParticle(bytes, it);
                                MinecraftTypes.readParticle(bytes);
                                return !bytes.isReadable();
                            });
                            if (particle == null) NOTES.append("no particle ").append(type).append('\n');
                            else scene.receive(new ClientboundLevelParticlesPacket((Particle) particle, false, false, 1.5, 64, -3.25, 0, 0, 0, i, 0, 0, i % 3, ClientboundLevelParticlesPacket.RandomizationType.values()[0]));
                        }
                    }
                }
                try (Scene scene = new Scene(out, "events", version)) {
                    for (var type : LevelEventType.values()) {
                        for (int data : new int[] {0, 1, 2, 3, 5, 9, 100, 4321, -1}) {
                            // The reader decides what the number means
                            ByteBuf bytes = Unpooled.buffer();
                            bytes.writeInt(type.getId());
                            MinecraftTypes.writePosition(bytes, Vector3i.from(1, 64, -3));
                            bytes.writeInt(data);
                            bytes.writeBoolean(data == 2);
                            // Not every event has every number
                            Object read = made(() -> new ClientboundLevelEventPacket(bytes.copy()), it -> true);
                            if (read != null) scene.receive(Scene.GAME.getClientboundId(ClientboundLevelEventPacket.class), bytes);
                        }
                    }
                }
            }
        }
    }

    interface Check<T> { boolean isRight(T value) throws Exception; }

    /** The first of some random values that Java can write and read, or nothing */
    static <T> T made(java.util.concurrent.Callable<T> maker, Check<T> check) {
        for (int attempt = 0; attempt < 100; attempt++) {
            try {
                T value = maker.call();
                if (check.isRight(value)) return value;
            } catch (Exception ignored) {
                // Not every random value can be written
            }
        }
        return null;
    }

    /** Most have none. For the others, one of the kinds of data fits. */
    static ParticleData particleData(ParticleType type) throws Exception {
        Object[] kinds = Vectors.CLASSES.stream().filter(it -> ParticleData.class.isAssignableFrom(it) && !it.isInterface()).toArray();
        int kind = Vectors.random.nextInt(kinds.length + 1);
        return kind == kinds.length ? null : (ParticleData) Vectors.construct((Class<?>) kinds[kind], Map.of(), 0);
    }

    /** What each state of a Java block is in Bedrock, and its shapes */
    static void blocks() throws Exception {
        try (PrintWriter out = file("blocks")) {
            int states = BlockRegistries.BLOCK_STATES.get().size();
            for (int version : GameProtocol.SUPPORTED_BEDROCK_PROTOCOLS) {
                var mappings = BlockRegistries.BLOCKS.forVersion(version);
                for (int state = 0; state < states; state++) line(out, String.valueOf(version), String.valueOf(state), String.valueOf(mappings.getBedrockBlockId(state)));
            }
            for (int state = 0; state < states; state++) {
                var collision = BlockRegistries.COLLISIONS.get(state);
                line(out, "collision", String.valueOf(state), collision == null ? "none" : boxes(collision.getBoundingBoxes()));
                line(out, "outline", String.valueOf(state), boxes(BlockRegistries.SHAPES.get(state)));
                line(out, "waterlogged", String.valueOf(state), String.valueOf(BlockRegistries.WATERLOGGED.get().get(state)));
                line(out, "interactive", String.valueOf(state), BlockRegistries.INTERACTIVE.get().get(state) + " " + BlockRegistries.INTERACTIVE_MAY_BUILD.get().get(state));
            }
        }
    }

    /** Every slot of every kind of window, in both directions */
    static void slots() throws Exception {
        try (PrintWriter out = file("slots")) {
            for (ContainerType type : ContainerType.values()) {
                var translator = InventoryTranslator.inventoryTranslator(type);
                if (translator == null) continue;
                int slots = translator.size + InventoryTranslator.PLAYER_INVENTORY_SIZE;
                for (int slot = 0; slot < slots; slot++) {
                    int java = slot;
                    line(out, "java", type.name(), "-", String.valueOf(slot), answer(() -> {
                        var bedrock = translator.javaSlotToBedrockContainer(java, null);
                        return String.join(" ", String.valueOf(translator.javaSlotToBedrock(java)), bedrock.container().name(), String.valueOf(bedrock.slot()), translator.getSlotType(java).name());
                    }));
                }
                for (ContainerSlotType container : ContainerSlotType.values()) {
                    // One line for all slots from 0 on
                    var answers = java.util.stream.IntStream.range(0, 54).mapToObj(slot -> {
                        var bedrock = new ItemStackRequestSlotData(container, slot, 0, new FullContainerName(container, null));
                        String answer = answer(() -> String.valueOf(translator.bedrockSlotToJava(bedrock)));
                        return answer.startsWith("throws") ? "!" : answer;
                    });
                    line(out, "bedrock", type.name(), container.name(), "0", String.join(" ", answers.toList()));
                }
            }
        }
    }

    static String boxes(BoundingBox[] boxes) {
        return String.join(" ", Arrays.stream(boxes).map(it -> java.util.stream.DoubleStream.of(it.getMiddleX(), it.getMiddleY(), it.getMiddleZ(), it.getSizeX(), it.getSizeY(), it.getSizeZ())
            .mapToObj(number -> Long.toHexString(Double.doubleToRawLongBits(number))).collect(java.util.stream.Collectors.joining(","))).toList());
    }

        static String quote(String text) {
        if (text == null) return "null";
        return '"' + text.replace("\\", "\\\\").replace("\"", "\\\"").replace("\n", "\\n").replace("\t", "\\t").replace("\r", "\\r") + '"';
    }

    static PrintWriter file(String name) throws Exception {
        Files.createDirectories(directory);
        return new PrintWriter(directory.resolve(name + ".tsv").toFile(), StandardCharsets.UTF_8);
    }

    static void line(PrintWriter out, String... fields) {
        out.print(String.join("\t", fields) + "\n");
    }
}
