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
import org.cloudburstmc.nbt.NbtMapBuilder;
import org.cloudburstmc.nbt.NbtType;
import org.cloudburstmc.protocol.bedrock.BedrockServerSession;
import org.cloudburstmc.protocol.bedrock.codec.BedrockCodec;
import org.cloudburstmc.protocol.bedrock.codec.BedrockCodecHelper;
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
import org.geysermc.geyser.session.DownstreamSession;
import org.geysermc.geyser.session.GeyserSession;
import org.geysermc.geyser.session.cache.registry.JavaRegistryTagCache;
import org.geysermc.geyser.text.GeyserLocale;
import org.geysermc.geyser.translator.inventory.InventoryTranslator;
import org.geysermc.geyser.translator.item.ItemTranslator;
import org.geysermc.geyser.translator.text.MessageTranslator;
import net.kyori.adventure.text.Component;
import org.cloudburstmc.protocol.bedrock.data.ModalFormCancelReason;
import org.cloudburstmc.protocol.bedrock.packet.ModalFormRequestPacket;
import org.cloudburstmc.protocol.bedrock.packet.ModalFormResponsePacket;
import org.geysermc.mcprotocollib.protocol.data.game.Holder;
import org.geysermc.mcprotocollib.protocol.data.game.ServerLink;
import org.geysermc.mcprotocollib.protocol.data.game.ServerLinkType;
import org.geysermc.mcprotocollib.protocol.packet.common.clientbound.ClientboundServerLinksPacket;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.ClientboundShowDialogGamePacket;
import java.util.OptionalInt;
import java.util.concurrent.TimeUnit;
import org.cloudburstmc.protocol.bedrock.data.command.CommandData;
import org.cloudburstmc.protocol.common.util.VarInts;
import org.geysermc.geyser.command.CommandRegistry;
import org.geysermc.geyser.command.standalone.StandaloneCloudCommandManager;
import org.geysermc.geyser.session.auth.AuthData;
import org.geysermc.geyser.session.auth.BedrockClientData;
import org.geysermc.mcprotocollib.protocol.data.game.command.*;
import org.geysermc.mcprotocollib.protocol.data.game.command.properties.*;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.ClientboundCommandsPacket;
import org.geysermc.mcprotocollib.network.codec.PacketDefinition;
import org.geysermc.mcprotocollib.network.packet.Packet;
import org.geysermc.mcprotocollib.network.packet.PacketRegistry;
import org.geysermc.mcprotocollib.network.session.ClientNetworkSession;
import org.geysermc.mcprotocollib.protocol.MinecraftProtocol;
import org.geysermc.mcprotocollib.protocol.codec.MinecraftCodec;
import org.geysermc.mcprotocollib.protocol.data.ProtocolState;
import org.geysermc.mcprotocollib.protocol.data.game.entity.EntityEvent;
import org.geysermc.mcprotocollib.protocol.data.game.entity.metadata.EntityMetadata;
import org.geysermc.mcprotocollib.protocol.data.game.entity.metadata.GlobalPos;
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
        if (wanted(only, "mixed")) mixed();
        if (wanted(only, "stories")) Stories.write();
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
                FAILURES.add(error.getClass().getSimpleName() + Arrays.stream(trace).filter(it -> it.getClassName().startsWith("org.geysermc")).findFirst().map(it -> " at " + it).orElse(""));
            }
        });
        // What `GeyserImpl.initialize` does, without everything that needs a network
        GeyserImpl geyser = GeyserImpl.load(bootstrap);
        // Without Geyser's own custom blocks and items: the tests of Rust share their registries, and don't have them
        Registries.load();
        MessageTranslator.init();
        // Nobody can say in which step another thread has a skin, so these are never there
        Field skins = org.geysermc.geyser.skin.SkinProvider.class.getDeclaredField("EXECUTOR_SERVICE");
        skins.setAccessible(true);
        skins.set(null, new java.util.concurrent.AbstractExecutorService() {
            @Override public void execute(Runnable task) { }
            @Override public void shutdown() { }
            @Override public List<Runnable> shutdownNow() { return List.of(); }
            @Override public boolean isShutdown() { return false; }
            @Override public boolean isTerminated() { return false; }
            @Override public boolean awaitTermination(long time, TimeUnit unit) { return true; }
        });
        Field scheduled = GeyserImpl.class.getDeclaredField("scheduledThread");
        scheduled.setAccessible(true);
        scheduled.set(geyser, java.util.concurrent.Executors.newSingleThreadScheduledExecutor());
        org.geysermc.geyser.util.CodeOfConductManager.load();
        Registries.WAYPOINT_STYLE_MAPPINGS.load();
        Packets.initGeyser();
        // Those of Geyser itself are left out, as the tests of Rust have no such registry
        Field commands = GeyserStandaloneBootstrap.class.getDeclaredField("commandRegistry");
        commands.setAccessible(true);
        commands.set(bootstrap, new CommandRegistry(geyser, new StandaloneCloudCommandManager(geyser)) {
            @Override public void export(GeyserSession session, List<CommandData> commands, Set<String> known) { }
            // The files with the permissions aren't there either. Here everybody may do what operators do.
            @Override public boolean hasPermission(org.geysermc.geyser.command.GeyserCommandSource source, String permission) { return permission.equals(org.geysermc.geyser.Permissions.SERVER_SETTINGS); }
        });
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
            // What Geyser does something about, so that a packet that none of the questions is about is seen
            line(out, "packets of the server", String.join(" ", Registries.JAVA_PACKET_TRANSLATORS.get().keySet().stream().map(Class::getSimpleName).sorted().toList()));
            line(out, "packets of the client", String.join(" ", Registries.BEDROCK_PACKET_TRANSLATORS.get().keySet().stream().map(Class::getSimpleName).sorted().toList()));
        }
    }

    static final UUID PLAYER = new UUID(0, 99);

    /** A session that is in the game, with what it sent */
    static GeyserSession session(BedrockCodec codec, List<BedrockPacket> sent) throws Exception {
        // Its event loop runs in this thread, so everything happens at once
        var channel = new EmbeddedChannel(new BedrockPacketCodec_v3());
        // What is to be done later is never due, no matter how long this computer needs
        channel.freezeTime();
        var peer = new GeyserBedrockPeer(channel, (it, id) -> null) {
            // What the entities send in a tick
            @Override public void sendPacketsImmediately(int from, int to, BedrockPacket... packets) { sent.addAll(List.of(packets)); }
        };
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
        // Who it is, as after the login. The same as in `session` of oracle.rs.
        Player.set(session, "authData", new AuthData("Steve", PLAYER, "2535400000000001", 0, ""));
        session.setClientData(GeyserImpl.GSON.fromJson("{\"GameVersion\": \"1.26.0\", \"LanguageCode\": \"en_US\", \"DeviceOS\": 1, \"UIProfile\": 1, \"CurrentInputMode\": 2, \"DefaultInputMode\": 2}", BedrockClientData.class));
        session.getPlayerEntity().uuid(PLAYER);
        session.getPlayerEntity().setUsername("Steve");
        tickNever(session);
        var helper = session.getUpstream().getCodecHelper();
        helper.setItemDefinitions(session.getItemMappings());
        helper.setBlockDefinitions(session.getBlockMappings());
        helper.setCameraPresetDefinitions(CameraDefinitions.CAMERA_DEFINITIONS);
        return session;
    }

    /** What the commands of Geyser itself do, whose registry isn't there */
    static void command(GeyserSession session, String name) {
        switch (name) {
            case "statistics" -> {
                session.setWaitingForStatistics(true);
                session.sendDownstreamGamePacket(new org.geysermc.mcprotocollib.protocol.packet.ingame.serverbound.ServerboundClientCommandPacket(org.geysermc.mcprotocollib.protocol.data.game.ClientCommand.REQUEST_STATS));
            }
            case "advancements" -> session.getAdvancementsCache().buildAndShowForm();
            case "settings" -> session.sendForm(org.geysermc.geyser.util.SettingsUtils.buildForm(session));
            case "offhand" -> session.requestOffhandSwap();
            case "options" -> session.openPauseScreenAdditions();
            case "quickactions" -> session.openQuickActions();
            case "gamerules" -> session.getGameRuleHandler().requestGamerules();
            default -> throw new IllegalArgumentException(name);
        }
    }

    /** Only with `~` */
    static void tickNever(GeyserSession session) throws Exception {
        Field field = GeyserSession.class.getDeclaredField("tickThread");
        field.setAccessible(true);
        if (field.get(session) instanceof java.util.concurrent.Future<?> ticks) ticks.cancel(false);
        field.set(session, session.getTickEventLoop().schedule(() -> { }, 1, TimeUnit.DAYS));
    }

    /**
     * A session that gets packets of the Java server, one after the other. The file has them with what the session
     * sends to Bedrock because of each. Both are in the bytes of the wire.
     */
    static final class Scene implements AutoCloseable {
        static final PacketRegistry GAME = MinecraftCodec.CODEC.getCodec(ProtocolState.GAME);
        static final PacketRegistry CONFIGURATION = MinecraftCodec.CODEC.getCodec(ProtocolState.CONFIGURATION);
        /** Often enough that a random number is another one at least once */
        static final int TIMES = 4;

        /** `>` and `<` are the packets of the Java server and to Bedrock, `^` and `v` those of the client and to the Java server, `#` is one of the Java server while it configures the player, `~` is a tick, and `+` some time */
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

        /** A twentieth of a second goes by */
        void tick() {
            receive(new Step("~", 0, "tick", "", new ArrayList<>()));
        }

        /** This many milliseconds go by, and what was due then happens */
        void wait(int milliseconds) {
            receive(new Step("+", milliseconds, "time", "", new ArrayList<>()));
        }

        /** A command of Geyser itself */
        void command(String name) {
            receive(new Step("=", 0, name, "", new ArrayList<>()));
        }

        /** Between a `ClientboundStartConfigurationPacket` and a `ClientboundFinishConfigurationPacket` */
        void configure(Packet packet) {
            ByteBuf bytes = Unpooled.buffer();
            int id = CONFIGURATION.getClientboundId(packet);
            ((PacketDefinition<Packet>) CONFIGURATION.getClientboundDefinition(id)).getSerializer().serialize(bytes, packet);
            receive(new Step("#", id, packet.getClass().getSimpleName(), ByteBufUtil.hexDump(bytes), new ArrayList<>()));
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
            // Each recipe has a random UUID, whose sixteen bytes are never the same
            var uuids = new java.util.BitSet();
            if (name.equals("CraftingDataPacket")) {
                int length = 0;
                for (int at = 0; at <= first.length(); at += 2) {
                    int here = at;
                    if (at < first.length() && !all.stream().allMatch(it -> it.regionMatches(here, first, here, 2))) length++;
                    else {
                        if (length > 8) uuids.set(at - 2 * length, at);
                        length = 0;
                    }
                }
            }
            for (int at = 0; at < first.length(); at++) {
                int here = at;
                if (all.stream().allMatch(it -> it.charAt(here) == first.charAt(here))) continue;
                if (uuids.get(at)) {
                    common.setCharAt(at / 2 * 2, '.');
                    common.setCharAt(at / 2 * 2 + 1, '.');
                    continue;
                }
                // A float has four bytes, and some of them may be the same by accident
                for (int near = Math.max(0, at / 2 * 2 - before); near < Math.min(first.length(), at / 2 * 2 + 8); near++) common.setCharAt(near, '.');
            }
            return common.toString();
        }

        /**
         * The hash of an item, which is another one after each start of Java: "GeyserHash" and an int. It has a
         * different number of bytes in the data of block entities and trades.
         */
        static String withoutHash(String name, String bytes) {
            if (name.equals("SpawnParticleEffectPacket")) return withoutBrightness(bytes);
            if (name.equals("BlockEntityDataPacket") || name.equals("UpdateTradePacket")) return bytes.replaceAll("(?<=47657973657248617368)([89a-f][0-9a-f])*[0-7][0-9a-f]", "00");
            return bytes.replaceAll("(?<=47657973657248617368)[0-9a-f]{8}", "00000000");
        }

        static final byte[] DUST = "[{\"name\":\"variable.geyseropt_from_color".getBytes(StandardCharsets.UTF_8);

        /**
         * Dust has a random brightness, whose number of digits is random as well. Only whether a part of the color is
         * zero stays. The text with it is the last thing in the packet, after its length.
         */
        static String withoutBrightness(String bytes) {
            int start = bytes.indexOf(ByteBufUtil.hexDump(DUST));
            if (start < 0) return bytes;
            String text = new String(ByteBufUtil.decodeHexDump(bytes.substring(start)), StandardCharsets.UTF_8);
            int digits = 2 * VarInts.sizeOfUnsignedInt(text.length());
            text = text.replaceAll("(?<part>\"\\.[rgb]\",\"value\":\\{\"type\":\"float\",\"value\":)0\\.\\d*[1-9]\\d*", "${part}1.0");
            ByteBuf made = Unpooled.buffer();
            VarInts.writeUnsignedInt(made, text.length());
            made.writeCharSequence(text, StandardCharsets.UTF_8);
            return bytes.substring(0, start - digits) + ByteBufUtil.hexDump(made);
        }
    }

    static final java.lang.reflect.Method TICK;
    static {
        try {
            TICK = GeyserSession.class.getDeclaredMethod("tick");
            TICK.setAccessible(true);
        } catch (ReflectiveOperationException error) {
            throw new IllegalStateException(error);
        }
    }

    /** Somebody who gets the packets */
    static final class Player {
        final BedrockCodec codec;
        final GeyserSession session;
        final List<Scene.Sent> sent = new ArrayList<>();
        final BedrockPacketHandler client;
        final MinecraftProtocol protocol = new MinecraftProtocol("Steve");
        /** What the packets for the Java server are written with */
        PacketRegistry registry = Scene.GAME;
        /** Geyser finds it in the connection, which is closed before it says goodbye */
        BedrockCodecHelper helper;
        int received = PLAYERS.incrementAndGet() % Scene.TIMES << 20;

        Player(String name, int version) throws Exception {
            codec = GameProtocol.getBedrockCodec(version);
            session = session(codec, new java.util.AbstractList<>() {
                @Override public boolean add(BedrockPacket packet) { return write(packet); }
                @Override public BedrockPacket get(int index) { throw new IndexOutOfBoundsException(); }
                @Override public int size() { return 0; }
            });
            helper = session.getUpstream().getCodecHelper();
            session.setSpawned(!name.startsWith("world"));
            // The others begin after the login
            if (session.isSpawned()) {
                session.setDimensionType(JavaRegistries.DIMENSION_TYPE.getOrThrow(session.javaRegistries(), 0));
                session.getPlayerEntity().setEntityId(77);
                set(session, "sentSpawnPacket", true);
                session.setLevels(new String[] {"minecraft:overworld", "a:b"});
            }
            enter(ProtocolState.GAME);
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

        /** As MCProtocolLib does before Geyser sees the packet */
        void enter(ProtocolState state) {
            protocol.setInboundState(state);
            protocol.setOutboundState(state);
            registry = MinecraftCodec.CODEC.getCodec(state);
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
                int id = registry.getServerboundId(packet);
                ((PacketDefinition<Packet>) registry.getServerboundDefinition(id)).getSerializer().serialize(bytes, packet);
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
                definition.getSerializer().serialize(bytes, helper, packet);
                sent.add(new Scene.Sent("<", definition.getId(), name, Scene.withoutHash(name, ByteBufUtil.hexDump(bytes))));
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
            // Otherwise the scoreboard waits for a thread that isn't there
            session.getWorldCache().getScoreboardSession().getPendingPacketsPerSecond().set(0);
            if (step.way.equals("~")) {
                try {
                    TICK.invoke(session);
                } catch (ReflectiveOperationException error) {
                    throw new IllegalStateException(error);
                }
            } else if (step.way.equals("=")) {
                command(session, step.name);
            } else if (step.way.equals("+")) {
                Covered.pass(step.id);
                ((EmbeddedChannel) session.getUpstream().getSession().getPeer().getChannel()).advanceTimeBy(step.id, TimeUnit.MILLISECONDS);
            } else if (step.way.equals("^")) {
                var definition = (BedrockPacketDefinition<BedrockPacket>) codec.getPacketDefinition(step.id);
                BedrockPacket read = definition.getFactory().get();
                definition.getSerializer().deserialize(bytes, helper, read);
                read.handle(client);
            } else {
                Packet read = registry.getClientboundDefinition(step.id).newInstance(bytes);
                if (step.name.equals("ClientboundStartConfigurationPacket")) enter(ProtocolState.CONFIGURATION);
                if (step.name.equals("ClientboundFinishConfigurationPacket")) enter(ProtocolState.GAME);
                Registries.JAVA_PACKET_TRANSLATORS.translate(read.getClass(), read, session, true);
                // Geyser starts to tick anew with another tick rate
                if (step.name.equals("ClientboundTickingStatePacket")) {
                    try {
                        tickNever(session);
                    } catch (Exception error) {
                        throw new IllegalStateException(error);
                    }
                }
            }
            // What Geyser does at once, but only after the packet
            ((EmbeddedChannel) session.getUpstream().getSession().getPeer().getChannel()).runPendingTasks();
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
        "ClientboundResourcePackPushPacket", "ClientboundTransferPacket", "ClientboundLowDiskSpaceWarningPacket", "ClientboundDelimiterPacket", "ClientboundBundlePacket", "ClientboundLevelChunkWithLightPacket",
        // Random values are never a dialog, see `dialogs`
        "ClientboundShowDialogGamePacket");

    static final Set<String> STORIES = Set.of("ClientboundBossEventPacket", "ClientboundTrackedWaypointPacket", "ClientboundPlayerInfoUpdatePacket");

    static TreeMap<Integer, PacketDefinition<?>> definitions() throws Exception {
        Field field = PacketRegistry.class.getDeclaredField("clientbound");
        field.setAccessible(true);
        return new TreeMap<>((Map<Integer, PacketDefinition<?>>) field.get(Scene.GAME));
    }

    /** What boss bars, waypoints and players in the list have, so that they are changed and removed too */
    static final UUID[] FEW = {new UUID(0, 1), new UUID(5, 6), new UUID(-7, 8), PLAYER};

    /** A packet with random values about one of these entities, or null if the values can't be written */
    static Packet any(PacketDefinition<?> definition, int... entities) {
        Class<?> type = definition.getPacketClass();
        Vectors.uuids = FEW;
        try {
            Packet packet = type == ClientboundCommandsPacket.class ? commands() : (Packet) Vectors.construct(type, Map.of(), 0);
            for (Field it : type.getDeclaredFields()) {
                if (it.getType() != int.class) continue;
                boolean container = Vectors.near && it.getName().equals("containerId");
                if (!container && !it.getName().equals("entityId")) continue;
                it.setAccessible(true);
                it.setInt(packet, container ? Vectors.random.nextInt(3) : entities[Vectors.random.nextInt(entities.length)]);
            }
            ByteBuf bytes = Unpooled.buffer();
            var any = (PacketDefinition<Packet>) definition;
            any.getSerializer().serialize(bytes, packet);
            if (bytes.readableBytes() > 1000) return null;
            any.newInstance(bytes);
            return bytes.isReadable() ? null : packet;
        } catch (Throwable ignored) {
            return null;
        } finally {
            Vectors.uuids = new UUID[0];
        }
    }

    /** The commands of a server: the root, a few commands, and what comes after them. Nothing leads back to what is before it, as Java doesn't come to an end then. */
    static ClientboundCommandsPacket commands() throws Exception {
        var random = Vectors.random;
        int commands = 1 + random.nextInt(3), size = 1 + commands + random.nextInt(10);
        var nodes = new CommandNode[size];
        for (int at = 0; at < size; at++) {
            int first = at == 0 ? 1 : Math.max(at + 1, 1 + commands), here = at;
            // Those without parameters become one command, whose name is that which Java's hash set has first
            int[] children = at == 0 ? java.util.stream.IntStream.rangeClosed(1, commands).toArray()
                : first >= size ? new int[0] : random.ints(random.nextInt(4) + (at <= commands ? 1 : 0), first, size).distinct().toArray();
            // Something that takes the same again and again
            if (at > commands && random.nextInt(10) == 0) children = java.util.stream.IntStream.concat(Arrays.stream(children), java.util.stream.IntStream.of(here)).toArray();
            boolean literal = at <= commands || random.nextInt(3) == 0;
            CommandParser parser = literal ? null : (CommandParser) Vectors.pick(CommandParser.values());
            CommandProperties properties = parser == null ? null : (CommandProperties) switch (parser) {
                case INTEGER, TIME -> new IntegerProperties(random.nextInt(5), Integer.MAX_VALUE);
                case LONG -> new LongProperties(random.nextInt(5), Long.MAX_VALUE);
                case FLOAT -> new FloatProperties(random.nextInt(5), Float.MAX_VALUE);
                case DOUBLE -> new DoubleProperties(random.nextInt(5), Double.MAX_VALUE);
                case ENTITY -> new EntityProperties(random.nextBoolean(), random.nextBoolean());
                case SCORE_HOLDER -> new ScoreHolderProperties(random.nextBoolean());
                case RESOURCE, RESOURCE_OR_TAG, RESOURCE_SELECTOR -> new ResourceProperties(Key.key(List.of("attribute", "enchantment", "entity_type", "mob_effect", "worldgen/biome", "block").get(random.nextInt(6))));
                default -> null;
            };
            String name = at == 0 ? null : at <= commands ? List.of("help", "Give", "tp", "a:b", "say").get((at + random.nextInt(2) * commands) % 5) : List.of("add", "remove", "list", "value", "x", "y", "to", "Targets").get(random.nextInt(8));
            var redirect = at > 0 && at <= commands && first < size && random.nextInt(8) == 0 ? OptionalInt.of(random.nextInt(first, size)) : OptionalInt.empty();
            nodes[at] = new CommandNode(at == 0 ? CommandType.ROOT : literal ? CommandType.LITERAL : CommandType.ARGUMENT, random.nextBoolean(), random.nextBoolean(), children, redirect, name, parser, properties, null, null);
        }
        return new ClientboundCommandsPacket(nodes, 0);
    }

    /** Something that a server wants to know, with everything that a dialog can have */
    static NbtMap dialog(int depth) {
        var random = Vectors.random;
        var dialog = NbtMap.builder();
        String type = List.of("notice", "server_links", "dialog_list", "multi_action", "confirmation").get(random.nextInt(depth > 2 ? 1 : 5));
        dialog.putString("type", random.nextBoolean() ? type : "minecraft:" + type);
        dialog.put("title", label());
        if (random.nextInt(3) == 0) dialog.put("external_title", label());
        if (random.nextBoolean()) dialog.putBoolean("can_close_with_escape", random.nextBoolean());
        if (random.nextBoolean()) dialog.putString("after_action", List.of("close", "none", "wait_for_response").get(random.nextInt(3)));
        java.util.function.Supplier<NbtMap> body = () -> random.nextInt(4) == 0 ? NbtMap.builder().putString("type", "item").build() : with("contents", label()).putString("type", "plain_message").build();
        if (random.nextInt(3) == 0) dialog.putCompound("body", body.get());
        else if (random.nextBoolean()) dialog.putList("body", NbtType.COMPOUND, body.get(), body.get());
        List<NbtMap> inputs = new ArrayList<>();
        for (int i = random.nextBoolean() ? 0 : random.nextInt(4); i > 0; i--) inputs.add(input("key" + i));
        if (!inputs.isEmpty()) dialog.putList("inputs", NbtType.COMPOUND, inputs);
        switch (type) {
            case "notice" -> { if (random.nextBoolean()) dialog.putCompound("action", button(depth)); }
            case "confirmation" -> dialog.putCompound("yes", button(depth)).putCompound("no", button(depth));
            case "multi_action" -> dialog.putList("actions", NbtType.COMPOUND, button(depth), button(depth));
            case "dialog_list" -> dialog.putList("dialogs", NbtType.COMPOUND, dialog(depth + 1), dialog(depth + 1));
            default -> { }
        }
        if (random.nextBoolean()) dialog.putCompound("exit_action", button(depth));
        return dialog.build();
    }

    static NbtMapBuilder with(String key, Object value) {
        var builder = NbtMap.builder();
        builder.put(key, value);
        return builder;
    }

    static Object label() {
        return Vectors.random.nextBoolean() ? Vectors.pick(new String[] {"", "Some text", "a\nb", "\u00a7cred"})
            : NbtMap.builder().putString(Vectors.random.nextBoolean() ? "text" : "translate", "gui.ok").putString("color", "gold").putBoolean("bold", Vectors.random.nextBoolean()).build();
    }

    static NbtMap input(String key) {
        var random = Vectors.random;
        String type = List.of("text", "boolean", "number_range", "single_option").get(random.nextInt(4));
        var input = with("label", label()).putString("type", type).putString("key", key);
        if (random.nextInt(3) == 0) input.putBoolean("label_visible", random.nextBoolean());
        switch (type) {
            case "text" -> { if (random.nextBoolean()) input.putString("initial", "abc").putInt("max_length", 2 + random.nextInt(5)); }
            case "boolean" -> { if (random.nextBoolean()) input.putBoolean("initial", random.nextBoolean()).putString("on_true", "yes").putString("on_false", "no"); }
            case "number_range" -> {
                input.putFloat("start", random.nextInt(5)).putFloat("end", 5 + random.nextInt(20) / 4f);
                if (random.nextBoolean()) input.putFloat("step", 0.25f).putFloat("initial", 5);
            }
            default -> input.putList("options", NbtType.COMPOUND, NbtMap.builder().putString("id", "one").build(),
                with("display", label()).putString("id", "two").putBoolean("initial", random.nextBoolean()).build());
        }
        return input.build();
    }

    static NbtMap button(int depth) {
        var random = Vectors.random;
        var button = with("label", label());
        if (random.nextInt(6) == 0) return button.build();
        var action = NbtMap.builder();
        switch (random.nextInt(6)) {
            case 0 -> action.putString("type", "open_url").putString("url", "https://example.com/a");
            case 1 -> action.putString("type", "run_command").putString("command", (String) Vectors.pick(new String[] {"/help", "say hello", "Give x", "nothing"}));
            case 2 -> action.putString("type", "show_dialog").putCompound("dialog", dialog(depth + 1));
            case 3 -> action.putString("type", "minecraft:custom").putString("id", "a:b").putCompound("payload", NbtMap.builder().putInt("x", 1).build());
            case 4 -> action.putString("type", "dynamic/run_command").putString("template", (String) Vectors.pick(new String[] {"say $(key1)", "$(key1) and $(key2)!", "tp $x $(nothing) "}));
            default -> action.putString("type", "dynamic/custom").putString("id", "c").putCompound("additions", NbtMap.builder().putString("more", "yes").build());
        }
        return button.putCompound("action", action.build()).build();
    }

    /** Fills in the form that came last, if there is one */
    static boolean fill(Scene scene) throws Exception { return fill(scene, true); }

    static boolean fill(Scene scene, boolean canClose) throws Exception {
        var random = Vectors.random;
        Scene.Sent form = scene.steps.getLast().answers.getFirst().stream().filter(it -> it.name.equals("ModalFormRequestPacket") || it.name.equals("ServerSettingsResponsePacket")).reduce((a, b) -> b).orElse(null);
        if (form == null) return false;
        var definition = (BedrockPacketDefinition<BedrockPacket>) scene.player.codec.getPacketDefinition(form.id);
        BedrockPacket asked = definition.getFactory().get();
        definition.getSerializer().deserialize(Unpooled.wrappedBuffer(ByteBufUtil.decodeHexDump(form.bytes)), BedrockVectors.helper(scene.player.codec), asked);
        int id = asked instanceof ModalFormRequestPacket it ? it.getFormId() : ((org.cloudburstmc.protocol.bedrock.packet.ServerSettingsResponsePacket) asked).getFormId();
        String data = asked instanceof ModalFormRequestPacket it ? it.getFormData() : ((org.cloudburstmc.protocol.bedrock.packet.ServerSettingsResponsePacket) asked).getFormData();
        var answer = new ModalFormResponsePacket();
        answer.setFormId(id);
        answer.setCancelReason(java.util.Optional.empty());
        var json = com.google.gson.JsonParser.parseString(data).getAsJsonObject();
        boolean canOnlyClose = json.get("type").getAsString().equals("form") && json.getAsJsonArray("buttons").isEmpty();
        if (canOnlyClose || canClose && random.nextInt(6) == 0) {
            answer.setCancelReason(java.util.Optional.of(ModalFormCancelReason.USER_CLOSED));
        } else {
            answer.setFormData(switch (json.get("type").getAsString()) {
                case "form" -> String.valueOf(random.nextInt(json.getAsJsonArray("buttons").size()));
                case "modal" -> String.valueOf(random.nextBoolean());
                default -> {
                    var values = new com.google.gson.JsonArray();
                    for (var part : json.getAsJsonArray("content")) {
                        switch (part.getAsJsonObject().get("type").getAsString()) {
                            case "input" -> values.add((String) Vectors.pick(new String[] {"", "abc", "a longer text \u00e4"}));
                            // Geyser remembers who agreed to a code of conduct for good, and then doesn't ask when this runs again
                            case "toggle" -> values.add(canClose && random.nextBoolean());
                            case "slider" -> values.add(random.nextBoolean() ? 5 : 5.25);
                            case "dropdown" -> values.add(random.nextInt(part.getAsJsonObject().getAsJsonArray("options").size()));
                            // Labels have no value
                            default -> values.add(com.google.gson.JsonNull.INSTANCE);
                        }
                    }
                    yield new com.google.gson.GsonBuilder().serializeNulls().create().toJson(values);
                }
            });
        }
        scene.receive(answer);
        return true;
    }

    /** Dialogs, whose forms the player fills in */
    static void dialogs(Scene scene) throws Exception {
        var random = Vectors.random;
        var commandsOfServer = definitions().values().stream().filter(it -> it.getPacketClass() == ClientboundCommandsPacket.class).findFirst().orElseThrow();
        for (int time = 0; time < 100 * MANY; time++) {
            while (time % 20 == 0) {
                Packet commands = any(commandsOfServer);
                if (commands == null) continue;
                scene.receive(commands);
                break;
            }
            if (time % 20 == 10) scene.receive(new ClientboundServerLinksPacket(List.of(new ServerLink(ServerLinkType.BUG_REPORT, null, "https://example.com/b"), new ServerLink(null, Component.text("Rules"), "https://example.com/c"))));
            scene.receive(new ClientboundShowDialogGamePacket(Holder.ofCustom(dialog(0))));
            if (random.nextInt(8) == 0) scene.receive(new org.geysermc.mcprotocollib.protocol.packet.common.clientbound.ClientboundClearDialogPacket());
            for (int i = 0; i < 6; i++) {
                if (!fill(scene)) break;
            }
        }
    }

    /** Every packet of the game with random values, next to a few entities */
    static void packets() throws Exception {
        var definitions = definitions();
        try (PrintWriter out = file("packets")) {
            for (var definition : definitions.values()) {
                Class<?> type = definition.getPacketClass();
                if (NOT_ALONE.contains(type.getSimpleName())) continue;
                Vectors.random = Vectors.random(type.getSimpleName());
                try (Scene scene = new Scene(out, type.getSimpleName(), GameProtocol.DEFAULT_BEDROCK_PROTOCOL)) {
                int id = 1;
                for (EntityType entity : List.of(EntityType.COW, EntityType.ZOMBIE, EntityType.ARMOR_STAND)) scene.receive(spawn(id++, entity));
                // Most of these mean nothing without one before
                int many = STORIES.contains(type.getSimpleName()) ? 8 * MANY : MANY, made = 0;
                for (int attempt = 0; attempt < 400 * many && made < 25 * many; attempt++) {
                    Packet packet = any(definition, 1, 2, 3);
                    if (packet == null) continue;
                    made++;
                    scene.receive(packet);
                }
                if (made == 0) NOTES.append("no packet of ").append(type.getSimpleName()).append('\n');
                }
            }
            try (Scene scene = clientScene(out, "ClientboundShowDialogGamePacket", GameProtocol.DEFAULT_BEDROCK_PROTOCOL)) { dialogs(scene); }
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
                        // The server knows of all that happened before, or not yet
                        if (random.nextInt(3) == 0) scene.receive(new org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.entity.player.ClientboundBlockChangedAckPacket(random.nextInt(4) == 0 ? 0 : 1000));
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
                try (Scene scene = new Scene(out, "world again", version)) { again(scene); }
            }
        }
    }

    /** What a server leaves behind when the player goes to another one, or dies */
    static final Set<String> LEFT_BEHIND = Set.of("ClientboundBossEventPacket", "ClientboundTrackedWaypointPacket", "ClientboundPlayerInfoUpdatePacket", "ClientboundPlayerInfoRemovePacket", "ClientboundUpdateAttributesPacket", "ClientboundUpdateMobEffectPacket", "ClientboundSetHealthPacket", "ClientboundSetExperiencePacket",
        "ClientboundGameEventPacket", "ClientboundOpenScreenPacket", "ClientboundSetTimePacket", "ClientboundPlayerAbilitiesPacket", "ClientboundSetCameraPacket", "ClientboundInitializeBorderPacket", "ClientboundSetPassengersPacket", "ClientboundCooldownPacket");

    /** Again and again to another server, or back to life */
    static void again(Scene scene) throws Exception {
        var random = Vectors.random;
        var definitions = definitions().values().stream().filter(it -> LEFT_BEHIND.contains(it.getPacketClass().getSimpleName())).toList();
        if (definitions.size() != LEFT_BEHIND.size()) throw new IllegalStateException("Some packets have another name: " + definitions.size());
        var values = GeyserEntityType.of(EntityType.PLAYER).definition().orElseThrow().translators();
        enter(scene);
        for (int time = 0; time < 100 * MANY; time++) {
            for (int id = 1; id <= 3; id++) {
                if (random.nextInt(4) == 0) scene.receive(spawn(id, (EntityType) Vectors.pick(new EntityType[] {EntityType.COW, EntityType.ZOMBIE, EntityType.HORSE})));
            }
            for (int i = random.nextInt(8); i > 0; i--) {
                var definition = definitions.get(random.nextInt(definitions.size()));
                while (random.nextInt(3) == 0 && !STORIES.contains(definition.getPacketClass().getSimpleName())) definition = definitions.get(random.nextInt(definitions.size()));
                Packet packet = any(definition, 1, 2, 3, 77);
                if (packet != null) scene.receive(packet);
            }
            int index = random.nextInt(values.size());
            if (values.get(index) != null) {
                var value = metadata(index, (MetadataType<Object>) (Object) values.get(index).acceptedType());
                if (value != null) scene.receive(new ClientboundSetEntityDataPacket(77, new EntityMetadata[] {value}));
            }
            var mode = GameMode.values()[random.nextInt(4)];
            var world = Key.key(List.of("minecraft:overworld", "minecraft:the_nether", "a:b").get(random.nextInt(3)));
            var death = random.nextInt(3) == 0 ? null : new GlobalPos(Key.key(List.of("minecraft:overworld", "minecraft:the_nether", "minecraft:the_end", "a:b").get(random.nextInt(4))), Vector3i.from(random.nextInt(-3000, 3000), random.nextInt(-64, 320), random.nextInt(-3000, 3000)));
            var info = new PlayerSpawnInfo(random.nextInt(4), world, mode, random.nextBoolean() ? null : mode, random.nextBoolean(), death, random.nextInt(3), 63);
            if (random.nextBoolean()) {
                scene.receive(new ClientboundRespawnPacket(info, random.nextBoolean(), random.nextBoolean()));
            } else {
                scene.receive(new ClientboundLoginPacket(77, random.nextBoolean(), new Key[] {world}, 20, 2 + random.nextInt(30), 8, random.nextBoolean(), random.nextBoolean(), random.nextBoolean(), info, false, false));
            }
            // Some servers send the next one before the player is anywhere
            if (random.nextInt(5) == 0) continue;
            scene.receive(new ClientboundPlayerPositionPacket(2 + time, 0.5, 64, 0.5, 0, 0, 0, 0, 0));
            if (random.nextInt(3) > 0) arrive(scene);
        }
    }

    /** What belongs together, by a part of the names of the packets. The last group has all others. */
    static final Map<String, String> AREAS = Map.of(
        "scoreboard", "Score|Objective|PlayerTeam|PlayerInfo|TabList",
        "containers", "Container|Screen|Merchant|OpenBook|CursorItem|PlayerInventory|HeldSlot|Recipe|Cooldown",
        "entities", "Entity|Entities|Passengers|Minecart|Vehicle|Hurt|Damage|Animate|Projectile|MobEffect|Attributes|Equipment|SetCamera|Combat|Health|Experience|Abilities",
        "border", "Border",
        "blocks", "Block|LevelEvent|LevelParticles|MapItem|Explode|Biomes|Light",
        "others", "");

    /** Packets of one area in any order, which are about the same few things, while the player walks and time goes by */
    static void mixed() throws Exception {
        BedrockVectors.load(Path.of(jar));
        try (PrintWriter out = file("mixed")) {
            for (String area : List.of("scoreboard", "containers", "entities", "border", "blocks", "others")) {
                Vectors.random = Vectors.random(area);
                BedrockVectors.random = Vectors.random;
                var random = Vectors.random;
                var definitions = definitions().values().stream().filter(it -> {
                    String name = it.getPacketClass().getSimpleName();
                    if (NOT_ALONE.contains(name) || name.equals("ClientboundKeepAlivePacket")) return false;
                    String first = List.of("scoreboard", "containers", "border", "blocks", "entities", "others").stream().filter(group -> java.util.regex.Pattern.compile(AREAS.get(group)).matcher(name).find()).findFirst().orElseThrow();
                    return first.equals(area);
                }).toList();
                try (Scene scene = new Scene(out, "world " + area, GameProtocol.DEFAULT_BEDROCK_PROTOCOL)) {
                    enter(scene);
                    Vectors.near = true;
                    List<EntityType> types = List.of(EntityType.COW, EntityType.HORSE, EntityType.ZOMBIE, EntityType.ARMOR_STAND, EntityType.MINECART, EntityType.OAK_BOAT, EntityType.PIG, EntityType.VILLAGER);
                    for (int id = 1; id <= 6; id++) scene.receive(spawn(id, types.get(id)));
                    float x = 0.5f, z = 0.5f;
                    for (int time = 0; time < 600 * MANY; time++) {
                        if (area.equals("entities") && random.nextInt(8) == 0) scene.receive(spawn(1 + random.nextInt(6), types.get(random.nextInt(types.size()))));
                        Packet packet = any(definitions.get(random.nextInt(definitions.size())), 1, 2, 3, 4, 5, 6, 77);
                        if (packet != null) scene.receive(packet);
                        if (random.nextInt(3) == 0) {
                            x = Math.clamp(x + random.nextInt(-3, 4) / 16f, -14, 14);
                            z = Math.clamp(z + random.nextInt(-3, 4) / 16f, -14, 14);
                            scene.receive(at(x, 64 + VanillaEntities.PLAYER_ENTITY_OFFSET, z));
                        }
                        if (random.nextInt(3) == 0) scene.tick();
                    }
                } finally {
                    Vectors.near = false;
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
        scene.receive(new ClientboundSetChunkCacheCenterPacket(0, 0));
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
