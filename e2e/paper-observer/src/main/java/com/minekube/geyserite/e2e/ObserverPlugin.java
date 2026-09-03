package com.minekube.geyserite.e2e;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.Set;
import org.bukkit.command.Command;
import org.bukkit.command.CommandSender;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.player.PlayerAnimationEvent;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerInteractEvent;
import org.bukkit.event.player.PlayerInteractEntityEvent;
import org.bukkit.plugin.java.JavaPlugin;

/**
 * Bounded, privacy-safe observer for the local Paper scenario. It records
 * exactly four static event labels; never a player name, UUID, chat message,
 * coordinate, address, stack trace or exception message.
 */
public final class ObserverPlugin extends JavaPlugin implements Listener {
    private static final Set<String> ALLOWED = Set.of("joined", "animation", "interact", "marker");
    private Path output;

    @Override public void onEnable() {
        output = getDataFolder().toPath().resolve("events.jsonl");
        try {
            Files.createDirectories(output.getParent());
            Files.deleteIfExists(output);
        } catch (IOException ignored) {
            // No raw error is retained: test fails because expected events are absent.
        }
        getServer().getPluginManager().registerEvents(this, this);
    }

    @EventHandler public void onJoin(PlayerJoinEvent event) { record("joined"); }
    @EventHandler public void onAnimation(PlayerAnimationEvent event) { record("animation"); }
    @EventHandler public void onInteract(PlayerInteractEvent event) { record("interact"); }
    @EventHandler public void onInteractEntity(PlayerInteractEntityEvent event) { record("interact"); }

    @Override public boolean onCommand(CommandSender sender, Command command, String label, String[] args) {
        if (sender instanceof Player && args.length == 1 && "marker-v1".equals(args[0])) {
            recordMarker(System.getenv("E2E_MARKER_NONCE"));
            return true;
        }
        return false;
    }

    private void record(String event) {
        if (!ALLOWED.contains(event)) return;
        try {
            Files.writeString(output, "{\"schema\":\"geyserite.paper-observer-v1\",\"v\":1,\"event\":\"" + event + "\"}\n",
                StandardCharsets.UTF_8, StandardOpenOption.CREATE, StandardOpenOption.APPEND);
        } catch (IOException ignored) {
            // Missing output is the bounded failure signal; do not log exception details.
        }
    }

    // This nonce is injected by the local test harness, is bounded before
    // launch, and is written only after Paper handles the fixed marker
    // command. It is neither player data nor command text.
    private void recordMarker(String nonce) {
        if (nonce == null || !nonce.matches("[A-Za-z0-9-]{1,32}")) {
            return;
        }
        long notBefore;
        try {
            notBefore = Long.parseLong(System.getenv().getOrDefault("E2E_MARKER_NOT_BEFORE_UNIX_MS", "0"));
        } catch (NumberFormatException ignored) {
            return;
        }
        long observedAt = System.currentTimeMillis();
        if (observedAt < notBefore) {
            return;
        }
        try {
            Files.writeString(output, "{\"schema\":\"geyserite.paper-observer-v1\",\"v\":1,\"event\":\"marker\",\"nonce\":\"" + nonce + "\",\"observed_at_unix_ms\":" + observedAt + "}\n",
                StandardCharsets.UTF_8, StandardOpenOption.CREATE, StandardOpenOption.APPEND);
        } catch (IOException ignored) {
            // Missing output is the bounded failure signal; do not log exception details.
        }
    }
}
