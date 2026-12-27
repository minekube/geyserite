import java.io.PrintWriter;
import java.util.ArrayList;
import java.util.EnumSet;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;


import net.kyori.adventure.text.Component;
import org.cloudburstmc.math.vector.Vector3d;

import org.cloudburstmc.math.vector.Vector3i;
import org.cloudburstmc.nbt.NbtMap;
import org.cloudburstmc.protocol.bedrock.data.PlayerAuthInputData;
import org.cloudburstmc.protocol.bedrock.data.command.CommandOriginData;
import org.cloudburstmc.protocol.bedrock.data.command.CommandOriginType;
import org.cloudburstmc.protocol.bedrock.data.entity.EntityEventType;
import org.cloudburstmc.protocol.bedrock.data.inventory.ItemData;
import org.cloudburstmc.protocol.bedrock.packet.*;
import org.geysermc.geyser.entity.VanillaEntities;
import org.geysermc.geyser.item.Items;
import org.geysermc.geyser.level.block.Blocks;
import org.geysermc.geyser.network.bedrock.GameProtocol;
import org.geysermc.geyser.registry.BlockRegistries;
import org.geysermc.mcprotocollib.auth.GameProfile;
import org.geysermc.mcprotocollib.network.packet.Packet;
import org.geysermc.mcprotocollib.protocol.codec.MinecraftCodec;
import org.geysermc.mcprotocollib.protocol.codec.MinecraftTypes;
import org.geysermc.mcprotocollib.protocol.data.game.KnownPack;
import org.geysermc.mcprotocollib.protocol.data.game.PlayerListEntry;
import org.geysermc.mcprotocollib.protocol.data.game.PlayerListEntryAction;
import org.geysermc.mcprotocollib.protocol.data.game.advancement.Advancement;
import org.geysermc.mcprotocollib.protocol.data.game.entity.EntityEvent;
import org.geysermc.mcprotocollib.protocol.data.game.entity.MinecartStep;
import org.geysermc.mcprotocollib.protocol.data.game.entity.object.Direction;
import org.geysermc.mcprotocollib.protocol.data.game.entity.player.GameMode;
import org.geysermc.mcprotocollib.protocol.data.game.entity.player.Hand;
import org.geysermc.mcprotocollib.protocol.data.game.entity.type.EntityType;
import org.geysermc.mcprotocollib.protocol.data.game.inventory.ContainerType;
import org.geysermc.mcprotocollib.protocol.data.game.inventory.VillagerTrade;
import org.geysermc.mcprotocollib.protocol.data.game.item.ItemStack;
import org.geysermc.mcprotocollib.protocol.data.game.item.component.*;
import org.geysermc.mcprotocollib.protocol.data.game.level.block.BlockChangeEntry;
import org.geysermc.mcprotocollib.protocol.data.game.level.block.value.*;
import org.geysermc.mcprotocollib.protocol.data.game.level.notify.GameEvent;
import org.geysermc.mcprotocollib.protocol.data.game.recipe.display.*;
import org.geysermc.mcprotocollib.protocol.data.game.recipe.display.slot.*;
import org.geysermc.mcprotocollib.protocol.data.game.scoreboard.*;
import org.geysermc.mcprotocollib.protocol.data.game.statistic.*;
import org.geysermc.mcprotocollib.protocol.packet.common.clientbound.*;
import org.geysermc.mcprotocollib.protocol.packet.configuration.clientbound.*;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.*;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.entity.*;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.entity.player.*;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.inventory.*;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.level.*;
import org.geysermc.mcprotocollib.protocol.packet.ingame.clientbound.scoreboard.*;

/**
 * Packets that only have an answer if others came before them: a score needs an objective that is shown, the bar of a
 * furnace needs one that is open, a page needs a book in the hand.
 */
final class Stories {
    static final UUID ALEX = new UUID(3, 4);

    interface Story { void tell(Oracle.Scene scene) throws Exception; }

    static void write() throws Exception {
        BedrockVectors.load(java.nio.file.Path.of(Oracle.jar));
        try (PrintWriter out = Oracle.file("stories")) {
            var stories = new java.util.LinkedHashMap<String, Story>();
            stories.put("world sidebar", Stories::sidebar);
            stories.put("world windows", Stories::windows);
            stories.put("world books", Stories::books);
            stories.put("world deeds", Stories::deeds);
            stories.put("world pistons", Stories::pistons);
            stories.put("world recipes", Stories::recipes);
            stories.put("world menus", Stories::menus);
            stories.put("world servers", Stories::servers);
            stories.put("world transfer", scene -> {
                // Its writer in Java forgets something
                var bytes = io.netty.buffer.Unpooled.buffer();
                MinecraftTypes.writeString(bytes, "play.example.com");
                MinecraftTypes.writeVarInt(bytes, 25565);
                MinecraftTypes.writeVarInt(bytes, 0);
                scene.receive(Oracle.Scene.GAME.getClientboundId(ClientboundTransferPacket.class), bytes);
            });
            for (var story : stories.entrySet()) {
                Vectors.random = Vectors.random(story.getKey());
                BedrockVectors.random = Vectors.random;
                Vectors.near = true;
                try (Oracle.Scene scene = new Oracle.Scene(out, story.getKey(), GameProtocol.DEFAULT_BEDROCK_PROTOCOL)) {
                    Oracle.enter(scene);
                    story.getValue().tell(scene);
                } finally {
                    Vectors.near = false;
                }
            }
        }
    }

    /** With random values that can be written */
    static <T extends Packet> T some(Class<T> type, int... entities) throws Exception {
        for (var definition : Oracle.definitions().values()) {
            if (definition.getPacketClass() != type) continue;
            while (true) {
                Packet packet = Oracle.any(definition, entities.length == 0 ? new int[] {1} : entities);
                if (packet == null) continue;
                // As Java reads it, which may be without a text that makes no sense
                var bytes = io.netty.buffer.Unpooled.buffer();
                ((org.geysermc.mcprotocollib.network.codec.PacketDefinition<Packet>) definition).getSerializer().serialize(bytes, packet);
                return type.cast(definition.newInstance(bytes));
            }
        }
        throw new IllegalArgumentException(type.getName());
    }

    @SafeVarargs static <T> T one(T... values) { return values[Vectors.random.nextInt(values.length)]; }

    static void player(Oracle.Scene scene) throws Exception {
        var entry = new PlayerListEntry(ALEX, new GameProfile(ALEX, "Alex"), true, 20, GameMode.SURVIVAL, null, false, 0, null, 0, null, null);
        scene.receive(new ClientboundPlayerInfoUpdatePacket(EnumSet.of(PlayerListEntryAction.ADD_PLAYER, PlayerListEntryAction.UPDATE_LISTED), new PlayerListEntry[] {entry}));
        scene.receive(new ClientboundAddEntityPacket(20, ALEX, EntityType.PLAYER, new org.geysermc.mcprotocollib.protocol.data.game.entity.object.GenericObjectData(0), 3.5, 64, 3.5, Vector3d.ZERO, 0, 0, 0));
    }

    /** Objectives in all places, and teams whose color chooses the sidebar */
    static void sidebar(Oracle.Scene scene) throws Exception {
        var random = Vectors.random;
        player(scene);
        String[] owners = {"Steve", "Alex", "Alex", "line 1", "line 2", "\u00a7cred", "#hidden"};
        for (int time = 0; time < 1200 * Oracle.MANY; time++) {
            String objective = one("a", "a", "b", "c"), team = one("red", "blue", "none");
            switch (random.nextInt(14)) {
                case 0, 1 -> {
                    // A server adds none that is there already
                    var action = one(ObjectiveAction.ADD, ObjectiveAction.ADD, ObjectiveAction.UPDATE, ObjectiveAction.UPDATE, ObjectiveAction.REMOVE);
                    if (action == ObjectiveAction.REMOVE) {
                        scene.receive(new ClientboundSetObjectivePacket(objective));
                        break;
                    }
                    ClientboundSetObjectivePacket packet;
                    do packet = some(ClientboundSetObjectivePacket.class); while (packet.getAction() == ObjectiveAction.REMOVE);
                    scene.receive(packet.withName(objective).withAction(action));
                }
                case 2, 3 -> {
                    var position = one(ScoreboardPosition.SIDEBAR, ScoreboardPosition.SIDEBAR, ScoreboardPosition.BELOW_NAME, ScoreboardPosition.PLAYER_LIST, ScoreboardPosition.SIDEBAR_TEAM_RED, ScoreboardPosition.SIDEBAR_TEAM_BLUE);
                    // Java never forgets what was there if something else comes in its place, and counts on for it
                    scene.receive(new ClientboundSetDisplayObjectivePacket(position, ""));
                    if (random.nextInt(8) > 0) scene.receive(new ClientboundSetDisplayObjectivePacket(position, objective));
                }
                case 4, 5, 6, 7, 8 -> {
                    // Always with a text of its own or never: Java throws if it is taken away again
                    String owner = one(owners);
                    boolean hasText = owner.equals("Alex") || owner.equals("line 1");
                    ClientboundSetScorePacket packet;
                    do packet = some(ClientboundSetScorePacket.class); while (hasText != (packet.getDisplay() != null));
                    scene.receive(packet.withOwner(owner).withObjective(objective).withValue(random.nextInt(-3, 30)));
                }
                case 9 -> scene.receive(new ClientboundResetScorePacket(one(owners), random.nextInt(4) == 0 ? null : objective));
                case 10 -> {
                    ClientboundSetPlayerTeamPacket packet;
                    do packet = some(ClientboundSetPlayerTeamPacket.class); while (packet.getAction() != TeamAction.CREATE && packet.getAction() != TeamAction.UPDATE);
                    if (packet.getAction() == TeamAction.CREATE) packet = packet.withPlayers(new String[] {one(owners)});
                    scene.receive(packet.withTeamName(team).withColor(one(TeamColor.RED, TeamColor.BLUE, TeamColor.GREEN)));
                }
                case 11 -> scene.receive(new ClientboundSetPlayerTeamPacket(team, one(TeamAction.ADD_PLAYER, TeamAction.ADD_PLAYER, TeamAction.REMOVE_PLAYER), new String[] {one(owners)}));
                case 12 -> { if (random.nextInt(3) == 0) scene.receive(new ClientboundSetPlayerTeamPacket(team)); }
                default -> scene.tick();
            }
        }
    }

    /** The client says that it got everything, as Geyser waits for that before it opens a window. Then time goes by. */
    static void wait(Oracle.Scene scene) {
        for (int i = 0; i < 3; i++) {
            if (scene.steps.getLast().answers().getFirst().stream().anyMatch(it -> it.name().equals("NetworkStackLatencyPacket"))) scene.receive(new NetworkStackLatencyPacket());
            scene.wait(50);
        }
    }

    static ItemStack item(Oracle.Scene scene) throws Exception {
        var random = Vectors.random;
        return switch (random.nextInt(4)) {
            case 0 -> null;
            case 1 -> Oracle.vanillaItem(scene.player.session);
            default -> new ItemStack(one(1, 35, Items.COAL.javaId(), Items.DIAMOND_SWORD.javaId(), Items.LAPIS_LAZULI.javaId(), Items.PAPER.javaId(), Items.POTION.javaId(), Items.EMERALD.javaId()), 1 + random.nextInt(3), new DataComponents(new HashMap<>()));
        };
    }

    /** Every kind of window, with what happens in it */
    static void windows(Oracle.Scene scene) throws Exception {
        var random = Vectors.random;
        for (int time = 0; time < 160 * Oracle.MANY; time++) {
            var type = ContainerType.values()[time % ContainerType.values().length];
            int id = 1 + time % 100;
            if (random.nextInt(4) == 0) scene.receive(some(ClientboundUpdateMobEffectPacket.class, 77));
            scene.receive(new ClientboundOpenScreenPacket(id, type, one(Component.text("a window"), Component.translatable("container.furnace"), Component.empty())));
            if (type == ContainerType.MERCHANT && random.nextInt(4) > 0) scene.receive(offers(id));
            if (random.nextInt(5) > 0) wait(scene);
            var open = scene.player.session.getOpenInventory();
            int size = open == null ? 9 : open.getSize();
            for (int i = random.nextInt(10); i >= 0; i--) {
                switch (random.nextInt(9)) {
                    case 0 -> {
                        ItemStack[] items = new ItemStack[size + 36];
                        for (int slot = 0; slot < items.length; slot++) items[slot] = random.nextInt(4) == 0 ? item(scene) : null;
                        if (type == ContainerType.LECTERN) items[0] = book(true, 7);
                        scene.receive(new ClientboundContainerSetContentPacket(id, i, items, random.nextInt(4) == 0 ? item(scene) : null));
                    }
                    case 1 -> scene.receive(new ClientboundContainerSetSlotPacket(id, i, random.nextInt(size + 36), type == ContainerType.LECTERN ? book(true, 7) : item(scene)));
                    case 2, 3, 4 -> scene.receive(new ClientboundContainerSetDataPacket(id, random.nextInt(10), one(0, 1, 2, 3, 5, 20, 100, 200, 1600, -1)));
                    case 5 -> {
                        if (type != ContainerType.MERCHANT) break;
                        scene.receive(offers(id));
                    }
                    case 6 -> {
                        switch (type) {
                            case LECTERN -> {
                                var turn = new LecternUpdatePacket();
                                turn.setPage(random.nextInt(5));
                                turn.setTotalPages(7);
                                turn.setBlockPosition(Vector3i.ZERO);
                                scene.receive(turn);
                            }
                            case CRAFTER_3X3 -> {
                                var toggle = new ToggleCrafterSlotRequestPacket();
                                toggle.setBlockPosition(Vector3i.ZERO);
                                toggle.setSlot((byte) random.nextInt(9));
                                toggle.setDisabled(random.nextBoolean());
                                scene.receive(toggle);
                            }
                            case MERCHANT -> {
                                var trade = new EntityEventPacket();
                                trade.setType(EntityEventType.COMPLETE_TRADE);
                                trade.setData(random.nextInt(3));
                                scene.receive(trade);
                            }
                            default -> { }
                        }
                    }
                    case 7 -> scene.tick();
                    default -> scene.receive(new ClientboundSetCursorItemPacket(item(scene)));
                }
            }
            switch (random.nextInt(4)) {
                case 0 -> scene.receive(new ClientboundContainerClosePacket(id));
                // The server opens the next one at once
                case 1 -> { }
                default -> close(scene, open == null ? -1 : open.getHolderId() == -1 ? -1 : scene.player.session.getInventoryHolder() == null ? -1 : scene.player.session.getInventoryHolder().bedrockId());
            }
            // The client also says that it closed what the server did
            if (scene.steps.getLast().answers().getFirst().stream().anyMatch(it -> it.way().equals("<") && it.name().equals("ContainerClosePacket")) && random.nextInt(3) > 0) close(scene, one(-1, id));
            wait(scene);
        }
    }

    static ClientboundMerchantOffersPacket offers(int id) {
        var random = Vectors.random;
        List<VillagerTrade> trades = new ArrayList<>();
        for (int trade = 1 + random.nextInt(4); trade > 0; trade--) {
            trades.add(new VillagerTrade(new VillagerTrade.ItemCost(Items.EMERALD.javaId(), 1 + random.nextInt(30), Map.of()), new ItemStack(Items.PAPER.javaId(), 1 + random.nextInt(4), new DataComponents(new HashMap<>())),
                random.nextBoolean() ? null : new VillagerTrade.ItemCost(Items.BOOK.javaId(), 1, Map.of()), random.nextInt(4) == 0, random.nextInt(-1, 5), 12, random.nextInt(9), random.nextInt(-3, 4), 0.05f * random.nextInt(5), random.nextInt(10)));
        }
        return new ClientboundMerchantOffersPacket(id, trades, 1 + random.nextInt(5), random.nextInt(200), random.nextBoolean(), random.nextBoolean());
    }

    static void close(Oracle.Scene scene, int id) {
        var close = new ContainerClosePacket();
        close.setId((byte) id);
        close.setType(org.cloudburstmc.protocol.bedrock.data.inventory.ContainerType.NONE);
        scene.receive(close);
    }

    static ItemStack book(boolean written, int pages) {
        var components = new DataComponents(new HashMap<>());
        if (written) {
            List<Filterable<Component>> texts = new ArrayList<>();
            for (int page = 0; page < pages; page++) texts.add(new Filterable<>(Vectors.rich(1), null));
            components.put(DataComponentTypes.WRITTEN_BOOK_CONTENT, new WrittenBookContent(new Filterable<>("A title", null), "Alex", 0, texts, true));
        } else if (pages > 0) {
            List<Filterable<String>> texts = new ArrayList<>();
            for (int page = 0; page < pages; page++) texts.add(new Filterable<>(one("", "text", "two\nlines", "a".repeat(250)), null));
            components.put(DataComponentTypes.WRITABLE_BOOK_CONTENT, new WritableBookContent(texts));
        }
        return new ItemStack((written ? Items.WRITTEN_BOOK : Items.WRITABLE_BOOK).javaId(), 1, components);
    }

    /** Books in the hand: written, signed, and shown by the server */
    static void books(Oracle.Scene scene) throws Exception {
        var random = Vectors.random;
        for (int time = 0; time < 400 * Oracle.MANY; time++) {
            if (time % 8 == 0) scene.receive(new ClientboundSetPlayerInventoryPacket(0, random.nextInt(8) == 0 ? item(scene) : book(random.nextInt(4) == 0, random.nextInt(5))));
            switch (random.nextInt(8)) {
                case 0 -> {
                    scene.receive(new ClientboundOpenBookPacket(one(Hand.MAIN_HAND, Hand.OFF_HAND)));
                    // Java gives the item in the hand another number then, and doesn't tell the client
                    scene.receive(new ClientboundSetPlayerInventoryPacket(0, null));
                    scene.receive(new ClientboundSetPlayerInventoryPacket(0, book(random.nextInt(4) == 0, random.nextInt(5))));
                }
                case 1 -> close(scene, -1);
                case 2 -> {
                    var turn = new LecternUpdatePacket();
                    turn.setPage(random.nextInt(4));
                    turn.setTotalPages(4);
                    turn.setBlockPosition(Vector3i.ZERO);
                    scene.receive(turn);
                }
                case 3 -> wait(scene);
                default -> {
                    var edit = new BookEditPacket();
                    edit.setAction(one(BookEditPacket.Action.REPLACE_PAGE, BookEditPacket.Action.REPLACE_PAGE, BookEditPacket.Action.ADD_PAGE, BookEditPacket.Action.DELETE_PAGE, BookEditPacket.Action.SWAP_PAGES, BookEditPacket.Action.SIGN_BOOK));
                    edit.setInventorySlot(0);
                    edit.setPageNumber(random.nextInt(6));
                    edit.setSecondaryPageNumber(random.nextInt(6));
                    edit.setText(one("", "abc", "\u00a7cred \u00e4", "more\nlines", "b".repeat(250)));
                    edit.setPhotoName("");
                    edit.setTitle(one("Title", "\u00a7lBold", "t".repeat(40)));
                    edit.setAuthor("Steve");
                    edit.setXuid("");
                    scene.receive(edit);
                }
            }
        }
    }

    /** What the client does in the world, in all game modes, and packets of the server that are about it. No other player, whose skin Java loads at a random moment */
    static void deeds(Oracle.Scene scene) throws Exception {
        var random = Vectors.random;
        List<EntityType> types = List.of(EntityType.COW, EntityType.HORSE, EntityType.MINECART, EntityType.OAK_BOAT, EntityType.ITEM_FRAME);
        for (int id = 1; id <= types.size(); id++) scene.receive(Oracle.spawn(id, types.get(id - 1)));
        int states = BlockRegistries.BLOCK_STATES.get().size();
        for (int time = 0; time < 1500 * Oracle.MANY; time++) {
            var near = Vector3i.from(random.nextInt(-2, 3), random.nextInt(62, 66), random.nextInt(-2, 3));
            long entity = scene.player.session.getEntityCache().getEntityByJavaId(1 + random.nextInt(5)).geyserId();
            switch (random.nextInt(25)) {
                case 0 -> {
                    var mode = one(GameMode.SURVIVAL, GameMode.CREATIVE, GameMode.CREATIVE, GameMode.SPECTATOR, GameMode.ADVENTURE);
                    scene.receive(new ClientboundGameEventPacket(GameEvent.CHANGE_GAME_MODE, mode));
                    scene.receive(new ClientboundPlayerAbilitiesPacket(mode == GameMode.CREATIVE, mode == GameMode.CREATIVE, false, mode == GameMode.CREATIVE, 0.05f, 0.1f));
                }
                case 1 -> scene.receive(new ClientboundEntityEventPacket(77, EntityEvent.from(24 + random.nextInt(5))));
                case 2 -> {
                    var pick = new BlockPickRequestPacket();
                    pick.setBlockPosition(near);
                    pick.setAddUserData(random.nextBoolean());
                    pick.setHotbarSlot(random.nextInt(9));
                    scene.receive(pick);
                }
                case 3 -> {
                    var pick = new EntityPickRequestPacket();
                    pick.setRuntimeEntityId(entity);
                    pick.setHotbarSlot(random.nextInt(9));
                    scene.receive(pick);
                }
                case 4 -> {
                    var command = new CommandRequestPacket();
                    command.setCommand(one("/say hello", "/  spaces  here ", "/", " ", "no command", "/tp \u00a7c1 2 3", "/help"));
                    command.setCommandOriginData(new CommandOriginData(CommandOriginType.PLAYER, new UUID(1, 2), "", 0));
                    scene.receive(command);
                }
                case 5 -> {
                    var difficulty = new SetDifficultyPacket();
                    difficulty.setDifficulty(random.nextInt(4));
                    scene.receive(difficulty);
                }
                case 6 -> {
                    var swing = new AnimatePacket();
                    swing.setAction(AnimatePacket.Action.SWING_ARM);
                    swing.setRuntimeEntityId(scene.player.session.getPlayerEntity().geyserId());
                    scene.receive(swing);
                }
                case 7, 8 -> {
                    var held = new MobEquipmentPacket();
                    held.setRuntimeEntityId(scene.player.session.getPlayerEntity().geyserId());
                    held.setItem(ItemData.AIR);
                    int slot = random.nextInt(9);
                    held.setInventorySlot(slot);
                    held.setHotbarSlot(slot);
                    scene.receive(held);
                }
                case 9 -> scene.receive(new ClientboundSetPlayerInventoryPacket(random.nextInt(9), item(scene)));
                case 10 -> {
                    scene.receive(new ClientboundOpenSignEditorPacket(near, random.nextBoolean()));
                    var text = NbtMap.builder().putString("Text", one("", "one line", "a\nb\nc\nd\ne", "a long line with many words that has to be put on more than one", "wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww")).build();
                    sign(scene, near, NbtMap.builder().putString("id", one("Sign", "HangingSign")).putCompound("FrontText", text).putCompound("BackText", NbtMap.builder().putString("Text", "behind").build()));
                }
                case 11 -> sign(scene, near, NbtMap.builder().putString("id", "JigsawBlock").putString("name", "a:b").putString("target", "minecraft:empty").putString("target_pool", "c").putString("final_state", "minecraft:air").putString("joint", one("rollable", "aligned")));
                case 12 -> {
                    var eat = new EntityEventPacket();
                    eat.setRuntimeEntityId(scene.player.session.getPlayerEntity().geyserId());
                    eat.setType(one(EntityEventType.EATING_ITEM, EntityEventType.COMPLETE_TRADE, EntityEventType.HURT));
                    eat.setData(random.nextInt(4));
                    scene.receive(eat);
                }
                case 13 -> scene.receive(new ServerSettingsRequestPacket());
                case 14 -> {
                    var changes = new BlockChangeEntry[1 + random.nextInt(4)];
                    for (int i = 0; i < changes.length; i++) changes[i] = new BlockChangeEntry(Vector3i.from(random.nextInt(16), 64 + random.nextInt(16), random.nextInt(16)), random.nextInt(3) == 0 ? 0 : random.nextInt(states));
                    scene.receive(new ClientboundSectionBlocksUpdatePacket(0, 4, 0, changes));
                }
                case 15 -> scene.receive(new ClientboundPlayerCombatKillPacket(one(77, 77, 1), Vectors.rich(2)));
                case 16 -> scene.receive(new ClientboundSetPassengersPacket(one(2, 3, 4), one(new int[] {77}, new int[] {77}, new int[0], new int[] {1})));
                case 17 -> scene.receive(new ClientboundMoveVehiclePacket(Vector3d.from(random.nextInt(-3, 4) / 2d, 64, random.nextInt(-3, 4) / 2d), random.nextInt(-180, 180), random.nextInt(-90, 90)));
                case 18 -> {
                    List<MinecartStep> steps = new ArrayList<>();
                    for (int i = random.nextInt(4); i > 0; i--) steps.add(new MinecartStep(Vector3d.from(random.nextInt(-3, 4) / 2d, 64, random.nextInt(-3, 4) / 2d), Vector3d.from(0.1, 0, 0), random.nextInt(-180, 180), random.nextInt(-90, 90), one(0.5f, 1f, 2f)));
                    scene.receive(new ClientboundMoveMinecartPacket(3, steps));
                }
                case 19 -> scene.receive(new ClientboundTickingStatePacket(one(20f, 20f, 10f, 40f), random.nextInt(4) == 0));
                case 20 -> scene.receive(advancements());
                case 21 -> {
                    var move = Oracle.at(random.nextInt(-3, 4) / 4f, 64 + VanillaEntities.PLAYER_ENTITY_OFFSET, random.nextInt(-3, 4) / 4f);
                    if (random.nextInt(3) == 0) move.getInputData().add(PlayerAuthInputData.MISSED_SWING);
                    scene.receive(move);
                }
                case 22 -> scene.wait(50);
                case 23 -> { if (random.nextInt(4) == 0) scene.wait(1000); }
                default -> scene.tick();
            }
        }
    }

    static void sign(Oracle.Scene scene, Vector3i position, org.cloudburstmc.nbt.NbtMapBuilder data) {
        var packet = new BlockEntityDataPacket();
        packet.setBlockPosition(position);
        packet.setData(data.putInt("x", position.getX()).putInt("y", position.getY()).putInt("z", position.getZ()).build());
        scene.receive(packet);
    }

    static ClientboundUpdateAdvancementsPacket advancements() {
        var random = Vectors.random;
        var advancements = new Advancement[1 + random.nextInt(2)];
        Map<String, Map<String, Long>> progress = new HashMap<>();
        for (int i = 0; i < advancements.length; i++) {
            String id = "a:" + (i * 3 + random.nextInt(3));
            var display = random.nextInt(5) == 0 ? null : new Advancement.DisplayData(Vectors.rich(1), Component.text("What it is"), new ItemStack(1, 1, new DataComponents(new HashMap<>())), one(Advancement.DisplayData.AdvancementType.values()), random.nextInt(4) > 0, random.nextBoolean());
            advancements[i] = new Advancement(id, List.of(List.of("done")), i == 0 ? null : "a:0", display, false, 0, 0);
            if (random.nextInt(3) > 0) progress.put(id, new HashMap<>(Map.of("done", random.nextInt(3) == 0 ? -1L : 5L)));
        }
        return new ClientboundUpdateAdvancementsPacket(random.nextInt(8) == 0, advancements, random.nextInt(4) == 0 ? new String[] {"a:1"} : new String[0], progress, true);
    }

    /** Pistons that push and pull other blocks, and the player next to them */
    static void pistons(Oracle.Scene scene) throws Exception {
        var random = Vectors.random;
        for (int time = 0; time < 60 * Oracle.MANY; time++) {
            var direction = one(Direction.values());
            var position = Vector3i.from(random.nextInt(-3, 4), 65, random.nextInt(-3, 4));
            boolean sticky = random.nextBoolean();
            String facing = direction.name().toLowerCase(java.util.Locale.ROOT);
            var facings = org.geysermc.geyser.level.block.property.Properties.FACING;
            var piston = (sticky ? Blocks.STICKY_PISTON : Blocks.PISTON).defaultBlockState()
                .withValue(facings, org.geysermc.geyser.level.physics.Direction.fromMCPL(direction));
            scene.receive(new ClientboundBlockUpdatePacket(new BlockChangeEntry(position, piston.javaId())));
            var front = position.add(org.geysermc.geyser.level.physics.Direction.fromMCPL(direction).getUnitVector());
            scene.receive(new ClientboundBlockUpdatePacket(new BlockChangeEntry(front, one(0, 1, 1, Blocks.SLIME_BLOCK.javaId(), Blocks.HONEY_BLOCK.javaId(), Blocks.OBSIDIAN.javaId()))));
            for (var action : List.of(PistonValueType.PUSHING, one(PistonValueType.PULLING, PistonValueType.CANCELLED_MID_PUSH))) {
                scene.receive(new ClientboundBlockEventPacket(position, action.ordinal(), direction.ordinal(), action, new PistonValue(direction), (sticky ? Blocks.STICKY_PISTON : Blocks.PISTON).javaId()));
                for (int tick = random.nextInt(6); tick >= 0; tick--) {
                    scene.wait(50);
                    scene.tick();
                    if (random.nextInt(3) == 0) scene.receive(Oracle.at(position.getX() + random.nextInt(3) / 2f, 65 + VanillaEntities.PLAYER_ENTITY_OFFSET, position.getZ() + random.nextInt(3) / 2f));
                }
            }
        }
    }

    /** The same item twice is a recipe that the client gets twice from Java, but only once from us */
    static List<SlotDisplay> different() {
        var items = new ArrayList<>(List.of(1, 35, 36, Items.COAL.javaId(), Items.PAPER.javaId(), Items.STICK.javaId()));
        java.util.Collections.shuffle(items, new java.util.Random(Vectors.random.nextInt()));
        return items.subList(0, 3).stream().map(item -> (SlotDisplay) (Vectors.random.nextBoolean() ? new ItemSlotDisplay(item) : new ItemStackSlotDisplay(new ItemStack(item, 1, new DataComponents(new HashMap<>()))))).toList();
    }

    static SlotDisplay slot(int depth) {
        var random = Vectors.random;
        int item = one(1, 1, 35, 36, Items.COAL.javaId(), Items.PAPER.javaId(), Items.DIAMOND.javaId(), Items.STICK.javaId(), Items.LEATHER_HELMET.javaId(), Items.DIAMOND_SWORD.javaId());
        return switch (random.nextInt(depth > 0 ? 5 : 12)) {
            case 0, 1, 2 -> new ItemSlotDisplay(item);
            case 3, 4 -> new ItemStackSlotDisplay(new ItemStack(item, 1 + random.nextInt(4), new DataComponents(new HashMap<>())));
            case 5 -> new EmptySlotDisplay();
            case 6 -> new CompositeSlotDisplay(random.nextBoolean() ? List.of(slot(1)) : different());
            case 7 -> new WithRemainderSlotDisplay(slot(1), slot(1));
            case 8 -> new OnlyWithComponentSlotDisplay(slot(1), DataComponentTypes.DYED_COLOR);
            case 9 -> new DyedSlotDisplay(new ItemSlotDisplay(Items.RED_DYE.javaId()), new ItemSlotDisplay(Items.LEATHER_HELMET.javaId()));
            case 10 -> new WithAnyPotionSlotDisplay(new ItemSlotDisplay(Items.POTION.javaId()));
            default -> new TagSlotDisplay(new HolderSet(it.unimi.dsi.fastutil.ints.IntList.of(item)));
        };
    }

    static RecipeDisplay recipe() {
        var random = Vectors.random;
        SlotDisplay result = slot(random.nextInt(4) == 0 ? 0 : 1), station = new ItemSlotDisplay(Items.CRAFTING_TABLE.javaId());
        switch (random.nextInt(6)) {
            case 0, 1 -> {
                int width = 1 + random.nextInt(3), height = 1 + random.nextInt(3);
                List<SlotDisplay> ingredients = new ArrayList<>();
                for (int i = 0; i < width * height; i++) ingredients.add(slot(random.nextInt(3)));
                return new ShapedCraftingRecipeDisplay(width, height, ingredients, result, station);
            }
            case 2, 3 -> {
                List<SlotDisplay> ingredients = new ArrayList<>();
                for (int i = random.nextInt(4); i >= 0; i--) ingredients.add(slot(random.nextInt(3)));
                return new ShapelessCraftingRecipeDisplay(ingredients, result, station);
            }
            case 4 -> { return new FurnaceRecipeDisplay(slot(0), new AnyFuelSlotDisplay(), result, station, 200, 0.1f); }
            default -> {
                if (random.nextBoolean()) return new StonecutterRecipeDisplay(slot(0), result, station);
                return new SmithingRecipeDisplay(slot(1), slot(1), slot(1), slot(1), station);
            }
        }
    }

    /** Recipes that the player learns and forgets, with and without a window for them */
    static void recipes(Oracle.Scene scene) throws Exception {
        var random = Vectors.random;
        int next = 0;
        for (int time = 0; time < 250 * Oracle.MANY; time++) {
            switch (random.nextInt(8)) {
                case 0, 1, 2, 3 -> {
                    List<ClientboundRecipeBookAddPacket.Entry> entries = new ArrayList<>();
                    for (int i = random.nextInt(4); i >= 0; i--) {
                        // Sometimes one that the client has already
                        int id = next > 0 && random.nextInt(6) == 0 ? random.nextInt(next) : next++;
                        entries.add(new ClientboundRecipeBookAddPacket.Entry(new RecipeDisplayEntry(id, recipe(), java.util.OptionalInt.empty(), random.nextInt(14), null), random.nextBoolean(), random.nextBoolean()));
                    }
                    scene.receive(new ClientboundRecipeBookAddPacket(entries, random.nextInt(6) == 0));
                }
                case 4 -> {
                    int[] ids = new int[random.nextInt(4)];
                    for (int i = 0; i < ids.length; i++) ids[i] = random.nextInt(next + 2);
                    scene.receive(new ClientboundRecipeBookRemovePacket(ids));
                }
                case 5 -> {
                    scene.receive(new ClientboundOpenScreenPacket(1 + time % 100, one(ContainerType.CRAFTING, ContainerType.SMITHING, ContainerType.STONECUTTER), Component.text("a window")));
                    wait(scene);
                    // What comes out of the ingredients in it, which the client only shows with a recipe for it
                    ItemStack[] items = new ItemStack[scene.player.session.getOpenInventory() == null ? 46 : scene.player.session.getOpenInventory().getSize() + 36];
                    items[1] = new ItemStack(Items.COAL.javaId(), 1, new DataComponents(new HashMap<>()));
                    items[2] = new ItemStack(Items.STICK.javaId(), 1, new DataComponents(new HashMap<>()));
                    scene.receive(new ClientboundContainerSetContentPacket(1 + time % 100, 0, items, null));
                    scene.receive(new ClientboundContainerSetSlotPacket(1 + time % 100, 0, 0, item(scene)));
                }
                case 6 -> {
                    scene.receive(new ClientboundContainerClosePacket(1));
                    wait(scene);
                }
                default -> {
                    scene.receive(new ClientboundContainerSetSlotPacket(0, 0, 1 + random.nextInt(4), item(scene)));
                    scene.receive(new ClientboundContainerSetSlotPacket(0, 0, 0, item(scene)));
                }
            }
        }
    }

    /** Another server behind the same proxy, which configures the player again */
    static void servers(Oracle.Scene scene) throws Exception {
        var random = Vectors.random;
        String version = MinecraftCodec.CODEC.getMinecraftVersion();
        for (int time = 0; time < 6 * Oracle.MANY; time++) {
            player(scene);
            scene.receive(new ClientboundAddEntityPacket(21, new UUID(1, 21), EntityType.COW, new org.geysermc.mcprotocollib.protocol.data.game.entity.object.GenericObjectData(0), 1.5, 64, 1.5, Vector3d.ZERO, 0, 0, 0));
            // Not with a form while it configures, as that waits until the window is closed
            if (time % 3 == 0) scene.receive(new ClientboundOpenScreenPacket(1, ContainerType.GENERIC_9X3, Component.text("a window")));
            if (time % 3 == 0) wait(scene);
            ClientboundSetObjectivePacket objective;
            do objective = some(ClientboundSetObjectivePacket.class); while (objective.getAction() == ObjectiveAction.REMOVE);
            scene.receive(objective.withName("a").withAction(ObjectiveAction.ADD));
            scene.receive(new ClientboundSetDisplayObjectivePacket(ScoreboardPosition.SIDEBAR, "a"));
            scene.receive(some(ClientboundSetScorePacket.class).withOwner("line 1").withObjective("a"));
            scene.receive(new ClientboundRecipeBookAddPacket(List.of(new ClientboundRecipeBookAddPacket.Entry(new RecipeDisplayEntry(time, recipe(), java.util.OptionalInt.empty(), 0, null), false, false)), true));
            scene.tick();
            scene.receive(new ClientboundLowDiskSpaceWarningPacket(io.netty.buffer.Unpooled.EMPTY_BUFFER));
            scene.receive(new ClientboundResourcePackPushPacket(new UUID(5, 5), "https://example.com/pack.zip", "", random.nextBoolean(), null));

            scene.receive(new ClientboundStartConfigurationPacket());
            scene.configure(new ClientboundSelectKnownPacks(List.of(new KnownPack("minecraft", "core", version), new KnownPack("minecraft", "core", "1.0"), new KnownPack("minecraft", "other", version), new KnownPack("a", "core", version))));
            for (var registry : Oracle.REGISTRIES.entrySet()) scene.configure(new ClientboundRegistryDataPacket(net.kyori.adventure.key.Key.key(registry.getKey()), registry.getValue()));
            scene.configure(new ClientboundUpdateEnabledFeaturesPacket(new net.kyori.adventure.key.Key[] {net.kyori.adventure.key.Key.key(one("vanilla", "minecart_improvements"))}));
            scene.configure(new ClientboundUpdateTagsPacket(Map.of()));
            scene.configure(new ClientboundPingPacket(time));
            scene.configure(new ClientboundKeepAlivePacket(time));
            scene.configure(new ClientboundStoreCookiePacket(net.kyori.adventure.key.Key.key("a:cookie"), new byte[] {1, 2}));
            scene.configure(new ClientboundResourcePackPushPacket(new UUID(5, 6), "https://example.com/pack.zip", "", random.nextBoolean(), null));
            if (time % 3 > 0) {
                // The player only stays if they agree
                scene.configure(new ClientboundCodeOfConductPacket("Be nice!"));
                Oracle.fill(scene, false);
            }
            if (time % 3 == 1) {
                scene.configure(new ClientboundShowDialogConfigurationPacket(Oracle.dialog(3)));
                Oracle.fill(scene);
                scene.configure(new ClientboundClearDialogPacket());
            }
            scene.tick();
            scene.configure(new ClientboundFinishConfigurationPacket());
            Oracle.enter(scene);
            scene.tick();
        }
    }

    /** The menus of Geyser: statistics, advancements, settings, rules of the world */
    static void menus(Oracle.Scene scene) throws Exception {
        var random = Vectors.random;
        // Java fails if the open tab is one that isn't there, so these stay
        // In the order that a hash map has, as Java's menu has that, and ours that of the server
        int[] order = {0, 2, 1, 4, 3, 5};
        var tabs = new Advancement[order.length];
        for (int i = 0; i < tabs.length; i++) tabs[i] = new Advancement("a:" + order[i], List.of(List.of("done")), null, new Advancement.DisplayData(Component.text("Tab " + i), Component.text("What it is"), new ItemStack(1, 1, new DataComponents(new HashMap<>())), Advancement.DisplayData.AdvancementType.TASK, false, false), false, 0, 0);
        scene.receive(new ClientboundUpdateAdvancementsPacket(true, tabs, new String[0], Map.of(), true));
        for (int time = 0; time < 160 * Oracle.MANY; time++) {
            switch (random.nextInt(12)) {
                case 0, 1 -> {
                    scene.command("statistics");
                    var statistics = new ClientboundAwardStatsPacket();
                    for (int i = random.nextInt(12); i > 0; i--) {
                        int item = one(1, 35, Items.COAL.javaId(), Items.DIAMOND_SWORD.javaId(), Items.WHEAT_SEEDS.javaId());
                        statistics.getStatistics().put(switch (random.nextInt(12)) {
                            case 0 -> new BreakBlockStatistic(1 + random.nextInt(300));
                            case 1 -> new BreakItemStatistic(item);
                            case 2 -> new CraftItemStatistic(item);
                            case 3 -> new UseItemStatistic(item);
                            case 4 -> new PickupItemStatistic(item);
                            case 5 -> new DropItemStatistic(item);
                            case 6 -> new KillEntityStatistic(one(EntityType.COW, EntityType.ZOMBIE));
                            case 7 -> new KilledByEntityStatistic(one(EntityType.CREEPER, EntityType.ZOMBIE));
                            default -> one(CustomStatistic.values());
                        }, one(0, 1, 19, 20, 99, 100, 1234, 72000, 123456789));
                    }
                    scene.receive(statistics);
                }
                case 2, 3 -> scene.command("advancements");
                case 4, 5 -> {
                    ClientboundUpdateAdvancementsPacket packet;
                    do packet = advancements(); while (packet.isReset() || packet.getRemovedAdvancements().length > 0 || java.util.Arrays.stream(packet.getAdvancements()).anyMatch(it -> it.getDisplayData() == null));
                    scene.receive(packet);
                }
                case 6 -> scene.receive(new ClientboundSelectAdvancementsTabPacket("a:" + random.nextInt(3)));
                case 7 -> scene.command("settings");
                case 8, 9 -> {
                    scene.receive(new ClientboundEntityEventPacket(77, EntityEvent.from(24 + random.nextInt(5))));
                    scene.command("gamerules");
                    if (random.nextInt(3) == 0) {
                        scene.wait(500);
                        if (random.nextBoolean()) Oracle.fill(scene);
                    }
                    Map<net.kyori.adventure.key.Key, String> rules = new java.util.TreeMap<>();
                    org.geysermc.geyser.registry.java.BuiltInJavaRegistries.GAME_RULE.forEachEntry(rule -> {
                        if (random.nextInt(4) == 0) rules.put(rule.key(), rule.data() instanceof org.geysermc.geyser.level.gamerule.GameRule.Bool ? one("true", "false") : one("1", "5", "7"));
                    });
                    scene.receive(new ClientboundGameRuleValuesPacket(rules));
                }
                case 10 -> scene.command(one("offhand", "options", "quickactions"));
                default -> {
                    var difficulty = new SetDifficultyPacket();
                    difficulty.setDifficulty(random.nextInt(4));
                    scene.receive(difficulty);
                    // Always the same one in a slot: Java only forgets those before when its garbage collector runs
                    int slot = random.nextInt(4);
                    var place = new org.geysermc.mcprotocollib.protocol.data.game.entity.metadata.GlobalPos(net.kyori.adventure.key.Key.key(slot % 2 == 0 ? "minecraft:overworld" : "minecraft:the_nether"), Vector3i.from(slot, 64, 5));
                    var compass = new DataComponents(new HashMap<>());
                    compass.put(DataComponentTypes.LODESTONE_TRACKER, new LodestoneTracker(place, true));
                    scene.receive(new ClientboundSetPlayerInventoryPacket(slot, new ItemStack(Items.COMPASS.javaId(), 1, compass)));
                    var track = new PositionTrackingDBClientRequestPacket();
                    track.setAction(PositionTrackingDBClientRequestPacket.Action.QUERY);
                    track.setTrackingId(1 + random.nextInt(4));
                    scene.receive(track);
                }
            }
            for (int i = 0; i < 5 && Oracle.fill(scene); i++);
        }
    }
}
