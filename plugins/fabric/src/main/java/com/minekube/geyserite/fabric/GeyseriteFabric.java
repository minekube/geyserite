package com.minekube.geyserite.fabric;

import com.minekube.geyserite.Geyserite;
import com.minekube.geyserite.Host;
import com.minekube.geyserite.JavaServer;
import com.mojang.brigadier.CommandDispatcher;
import com.mojang.brigadier.builder.RequiredArgumentBuilder;
import com.mojang.brigadier.context.CommandContext;
import io.netty.channel.ChannelFuture;
import java.lang.reflect.Field;
import java.nio.file.Path;
import java.util.List;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.fabric.api.command.v2.CommandRegistrationCallback;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.fabricmc.fabric.api.permission.v1.PermissionPredicates;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.commands.Commands;
import net.minecraft.commands.arguments.StringArgument;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.network.ServerConnectionListener;
import net.minecraft.server.permissions.PermissionLevel;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/** For a dedicated server with Fabric. */
public final class GeyseriteFabric implements DedicatedServerModInitializer, Host {
    private static final Logger LOGGER = LoggerFactory.getLogger("Geyserite");

    private final Geyserite geyserite = new Geyserite(this);

    @Override
    public void onInitializeServer() {
        ServerLifecycleEvents.SERVER_STARTED.register(this::start);
        ServerLifecycleEvents.SERVER_STOPPING.register(server -> geyserite.stop());
        CommandRegistrationCallback.EVENT.register((dispatcher, registries, environment) -> register(dispatcher));
    }

    private void start(MinecraftServer server) {
        if (FabricLoader.getInstance().isModLoaded("fabricproxy-lite")) {
            geyserite.refuse("This server only takes players from a proxy, so Geyserite has to be installed there and not"
                    + " here. For Velocity there is geyserite-velocity.jar.");
            return;
        }
        if (floodgateFolder() != null) {
            letFloodgateBeFirst(server);
        }
        geyserite.start(new JavaServer(server.getLocalIp(), server.getPort(), false));
    }

    /** Nobody offers the open ports of the server, and a mixin for them could stop the start of a newer Minecraft. */
    private static void letFloodgateBeFirst(MinecraftServer server) {
        try {
            Field field = ServerConnectionListener.class.getDeclaredField("channels");
            field.setAccessible(true);
            List<?> channels = (List<?>) field.get(server.getConnection());
            synchronized (channels) {
                channels.forEach(it -> FloodgateFirst.install(((ChannelFuture) it).channel()));
            }
        } catch (ReflectiveOperationException | RuntimeException | LinkageError error) {
            LOGGER.warn("Floodgate may miss a Bedrock player now and then, who has to join again: {}", error.toString());
        }
    }

    private void register(CommandDispatcher<CommandSourceStack> dispatcher) {
        var geyserite = Commands.literal("geyserite")
                // Mods for permissions know it as geyserite:command
                .requires(PermissionPredicates.require(
                        Identifier.fromNamespaceAndPath("geyserite", "command"), PermissionLevel.ADMINS))
                .executes(context -> run(context, ""))
                .then(words(""));
        // The game suggests these by itself
        for (String name : this.geyserite.suggest(new String[0])) {
            geyserite.then(Commands.literal(name).executes(context -> run(context, name)).then(words(name + " ")));
        }
        dispatcher.register(geyserite);
    }

    /** Everything that is typed behind the start of a command. */
    private RequiredArgumentBuilder<CommandSourceStack, String> words(String start) {
        return Commands.argument("words", StringArgument.greedyString())
                .executes(context -> run(context, start + StringArgument.getString(context, "words")));
    }

    private int run(CommandContext<CommandSourceStack> context, String command) {
        CommandSourceStack source = context.getSource();
        String[] words = command.isBlank() ? new String[0] : command.strip().split(" +");
        geyserite.command(words, source.getEntity() == null, line -> source.sendSystemMessage(Component.literal(line)));
        return 1;
    }

    @Override
    public Path folder() {
        return FabricLoader.getInstance().getConfigDir().toAbsolutePath().resolve("geyserite");
    }

    @Override
    public Path geyserFolder() {
        return folder().resolveSibling("Geyser-Fabric");
    }

    @Override
    public boolean hasGeyser() {
        return FabricLoader.getInstance().isModLoaded("geyser-fabric");
    }

    @Override
    public Path floodgateFolder() {
        return FabricLoader.getInstance().isModLoaded("floodgate") ? folder().resolveSibling("floodgate") : null;
    }

    @Override
    public void log(Level level, String line) {
        switch (level) {
            case INFO -> LOGGER.info("{}", line);
            case WARN -> LOGGER.warn("{}", line);
            case ERROR -> LOGGER.error("{}", line);
        }
    }
}
