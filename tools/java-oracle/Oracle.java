import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.buffer.Unpooled;
import io.netty.channel.embedded.EmbeddedChannel;
import java.io.PrintWriter;
import java.lang.reflect.Field;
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
import net.kyori.adventure.text.Component;
import org.cloudburstmc.nbt.NbtMap;
import org.cloudburstmc.nbt.NbtType;
import org.cloudburstmc.protocol.bedrock.BedrockServerSession;
import org.cloudburstmc.protocol.bedrock.codec.BedrockCodec;
import org.cloudburstmc.protocol.bedrock.data.inventory.ContainerSlotType;
import org.cloudburstmc.protocol.bedrock.data.inventory.FullContainerName;
import org.cloudburstmc.protocol.bedrock.data.inventory.ItemData;
import org.cloudburstmc.protocol.bedrock.data.inventory.itemstack.request.ItemStackRequestSlotData;
import org.cloudburstmc.protocol.bedrock.netty.codec.packet.BedrockPacketCodec_v3;
import org.cloudburstmc.protocol.bedrock.packet.BedrockPacket;
import org.cloudburstmc.math.vector.Vector3d;
import org.geysermc.geyser.GeyserImpl;
import org.geysermc.geyser.api.event.lifecycle.GeyserDefineCustomBlocksEvent;
import org.geysermc.geyser.api.event.lifecycle.GeyserDefineCustomItemsEvent;
import org.geysermc.geyser.entity.GeyserEntityType;
import org.geysermc.geyser.impl.camera.CameraDefinitions;
import org.geysermc.geyser.platform.standalone.GeyserStandaloneLogger;
import org.geysermc.geyser.network.bedrock.GameProtocol;
import org.geysermc.geyser.network.bedrock.GeyserBedrockPeer;
import org.geysermc.geyser.platform.standalone.GeyserStandaloneBootstrap;
import org.geysermc.geyser.configuration.GeyserRemoteConfig;
import org.geysermc.erosion.packet.Packets;
import org.geysermc.geyser.level.physics.BoundingBox;
import org.geysermc.geyser.registry.BlockRegistries;
import org.geysermc.geyser.registry.mappings.BuiltInMappings;
import org.geysermc.geyser.registry.Registries;
import org.geysermc.geyser.registry.java.BuiltInJavaRegistries;
import org.geysermc.geyser.session.GeyserSession;
import org.geysermc.geyser.session.cache.registry.JavaRegistryTagCache;
import org.geysermc.geyser.text.GeyserLocale;
import org.geysermc.geyser.translator.inventory.InventoryTranslator;
import org.geysermc.geyser.translator.item.ItemTranslator;
import org.geysermc.geyser.translator.text.MessageTranslator;
import org.geysermc.mcprotocollib.network.codec.PacketDefinition;
import org.geysermc.mcprotocollib.network.packet.Packet;
import org.geysermc.mcprotocollib.network.packet.PacketRegistry;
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
    static final StringBuilder NOTES = new StringBuilder();

    public static void main(String[] args) throws Exception {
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
        geyser.eventBus().subscribe(geyser, GeyserDefineCustomBlocksEvent.class, BuiltInMappings::registerBlocks);
        geyser.eventBus().subscribe(geyser, GeyserDefineCustomItemsEvent.class, BuiltInMappings::registerItems);
        Registries.load();
        MessageTranslator.init();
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

        /** What came in, and per time what went out */
        record Step(int id, String name, String bytes, List<List<Sent>> answers) { }
        record Sent(int id, String name, String bytes) { }

        final PrintWriter out;
        final String name;
        final int version;
        final List<Step> steps = new ArrayList<>();
        Player player;

        Scene(PrintWriter out, String name, int version) throws Exception {
            this.out = out;
            this.name = name;
            this.version = version;
            player = new Player(version);
        }

        void receive(Packet packet) {
            ByteBuf bytes = Unpooled.buffer();
            int id = GAME.getClientboundId(packet);
            ((PacketDefinition<Packet>) GAME.getClientboundDefinition(id)).getSerializer().serialize(bytes, packet);
            receive(id, bytes);
        }

        void receive(int id, ByteBuf bytes) {
            Step step = new Step(id, GAME.getClientboundClass(id).getSimpleName(), ByteBufUtil.hexDump(bytes), new ArrayList<>());
            steps.add(step);
            step.answers.add(player.receive(step));
        }

        /** Does all of it again a few times: Geyser has random numbers in some packets, such as the pitch of sounds */
        @Override public void close() throws Exception {
            for (int time = 1; time < TIMES; time++) {
                player = new Player(version);
                for (Step step : steps) step.answers.add(player.receive(step));
            }
            line(out, "scene", String.valueOf(version), name);
            for (Step step : steps) {
                line(out, ">", String.valueOf(step.id), step.name, step.bytes);
                var kinds = step.answers.stream().map(it -> it.stream().map(Sent::id).toList()).distinct().count();
                if (kinds > 1) {
                    line(out, "!", "-1", "random", "");
                    continue;
                }
                for (int i = 0; i < step.answers.getFirst().size(); i++) {
                    int at = i;
                    Sent sent = step.answers.getFirst().get(i);
                    line(out, sent.id < 0 ? "!" : "<", String.valueOf(sent.id), sent.name, common(step.answers.stream().map(it -> it.get(at).bytes).toList()));
                }
            }
        }

        /** The bytes, with dots for each number that isn't always the same */
        static String common(List<String> all) {
            String first = all.getFirst();
            if (all.stream().anyMatch(it -> it.length() != first.length())) return "?";
            StringBuilder common = new StringBuilder(first);
            for (int at = 0; at < first.length(); at++) {
                int here = at;
                if (all.stream().allMatch(it -> it.charAt(here) == first.charAt(here))) continue;
                // A float has four bytes, and some of them may be the same by accident
                for (int near = Math.max(0, at / 2 * 2 - 6); near < Math.min(first.length(), at / 2 * 2 + 8); near++) common.setCharAt(near, '.');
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
        int received = PLAYERS.incrementAndGet() % Scene.TIMES << 20;

        Player(int version) throws Exception {
            codec = GameProtocol.getBedrockCodec(version);
            session = session(codec, new java.util.AbstractList<>() {
                @Override public boolean add(BedrockPacket packet) { return write(packet); }
                @Override public BedrockPacket get(int index) { throw new IndexOutOfBoundsException(); }
                @Override public int size() { return 0; }
            });
            session.setSpawned(true);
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
                sent.add(new Scene.Sent(definition.getId(), name, Scene.withoutHash(ByteBufUtil.hexDump(bytes))));
            } catch (Throwable error) {
                sent.add(new Scene.Sent(-1, name, error.getClass().getSimpleName()));
            }
            return true;
        }

        List<Scene.Sent> receive(Scene.Step step) {
            // Java sees what it reads, not what this made up
            Packet read = Scene.GAME.getClientboundDefinition(step.id).newInstance(Unpooled.wrappedBuffer(ByteBufUtil.decodeHexDump(step.bytes)));
            FAILURES.clear();
            sent.clear();
            randomNumbers(++received);
            Registries.JAVA_PACKET_TRANSLATORS.translate(read.getClass(), read, session, true);
            FAILURES.forEach(failure -> sent.add(new Scene.Sent(-1, "throws", failure)));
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

    /** A tag as text, with sorted keys and the exact types */
    static String nbt(Object tag) {
        return switch (tag) {
            case null -> "-";
            case NbtMap map -> "{" + String.join(",", new TreeMap<>(map).entrySet().stream()
                // The same item has another hash after each start
                .map(it -> quote(it.getKey()) + ":" + (it.getKey().equals("GeyserHash") ? "hash" : nbt(it.getValue()))).toList()) + "}";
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
                            MinecraftTypes.writePosition(bytes, org.cloudburstmc.math.vector.Vector3i.from(1, 64, -3));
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
                    for (int slot = 0; slot < 54; slot++) {
                        var bedrock = new ItemStackRequestSlotData(container, slot, 0, new FullContainerName(container, null));
                        line(out, "bedrock", type.name(), container.name(), String.valueOf(slot), answer(() -> String.valueOf(translator.bedrockSlotToJava(bedrock))));
                    }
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
