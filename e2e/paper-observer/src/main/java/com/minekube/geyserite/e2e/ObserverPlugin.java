package com.minekube.geyserite.e2e;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import org.bukkit.command.Command;
import org.bukkit.command.CommandSender;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.player.PlayerAnimationEvent;
import org.bukkit.event.player.PlayerCommandPreprocessEvent;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerInteractEvent;
import org.bukkit.event.player.PlayerInteractEntityEvent;
import org.bukkit.plugin.java.JavaPlugin;

/**
 * Bounded, privacy-safe observer for the local Paper scenario. It records
 * only bounded static event labels; never a player name, UUID, chat message,
 * coordinate, address, stack trace or exception message.
 */
public final class ObserverPlugin extends JavaPlugin implements Listener {
    private static final Set<String> ALLOWED = Set.of("paper_ready", "joined", "floodgate_identity", "animation", "interact", "command_preprocess", "command_dispatch", "marker_sender_player", "marker_args_exact", "marker_nonce_valid", "marker_time_fresh", "marker");
    private final Set<String> recorded = ConcurrentHashMap.newKeySet();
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
        record("paper_ready");
    }

    @EventHandler public void onJoin(PlayerJoinEvent event) {
        record("joined");
        // Only the boolean API result is recorded; no identity value crosses
        // this boundary. The ordinary Paper fixture has no Floodgate plugin.
        if (isFloodgatePlayer(event.getPlayer().getUniqueId())) {
            record("floodgate_identity");
        }
    }
    @EventHandler public void onAnimation(PlayerAnimationEvent event) { record("animation"); }
    @EventHandler public void onInteract(PlayerInteractEvent event) { record("interact"); }
    @EventHandler public void onInteractEntity(PlayerInteractEntityEvent event) { record("interact"); }
    @EventHandler public void onCommandPreprocess(PlayerCommandPreprocessEvent event) { record("command_preprocess"); }

    @Override public boolean onCommand(CommandSender sender, Command command, String label, String[] args) {
        // This plugin is invoked only for its registered command. Record the
        // dispatch boundary before inspecting any command arguments or nonce.
        record("command_dispatch");
        if (!(sender instanceof Player)) return false;
        record("marker_sender_player");
        if (!hasExactMarkerArgs(args)) return false;
        record("marker_args_exact");

        String nonce = System.getenv("E2E_MARKER_NONCE");
        if (!validMarkerNonce(nonce)) return false;
        record("marker_nonce_valid");

        long observedAt = System.currentTimeMillis();
        long localNow = System.currentTimeMillis();
        if (!MarkerClock.isFresh(observedAt, localNow, System.getenv("E2E_MARKER_NOT_BEFORE_UNIX_MS"))) return false;
        record("marker_time_fresh");
        return recordMarker(nonce, observedAt);
    }

    private void record(String event) {
        if (!ALLOWED.contains(event) || !recorded.add(event)) return;
        try {
            Files.writeString(output, "{\"schema\":\"geyserite.paper-observer-v1\",\"v\":1,\"event\":\"" + event + "\"}\n",
                StandardCharsets.UTF_8, StandardOpenOption.CREATE, StandardOpenOption.APPEND);
        } catch (IOException ignored) {
            // Missing output is the bounded failure signal; do not log exception details.
        }
    }

    private boolean isFloodgatePlayer(java.util.UUID playerId) {
        if (getServer().getPluginManager().getPlugin("floodgate") == null) {
            return false;
        }
        try {
            Class<?> apiClass = Class.forName("org.geysermc.floodgate.api.FloodgateApi");
            Object api = apiClass.getMethod("getInstance").invoke(null);
            return (boolean) apiClass.getMethod("isFloodgatePlayer", java.util.UUID.class).invoke(api, playerId);
        } catch (ReflectiveOperationException ignored) {
            // A missing/incompatible API is a bounded failed observation, not a log sink.
            return false;
        }
    }

    // This nonce is injected by the local test harness, is bounded before
    // launch, and is written only after Paper handles the fixed marker
    // command. It is neither player data nor command text.
    static boolean hasExactMarkerArgs(String[] args) {
        return args.length == 1 && "marker-v1".equals(args[0]);
    }

    static boolean validMarkerNonce(String nonce) {
        return nonce != null && nonce.matches("[A-Za-z0-9-]{1,32}");
    }

    // The marker is the terminal confirmation. Add it to the one-shot set only
    // after its fixed, bounded record reached the observer file.
    private synchronized boolean recordMarker(String nonce, long observedAt) {
        if (recorded.contains("marker")) return false;
        try {
            Files.writeString(output, "{\"schema\":\"geyserite.paper-observer-v1\",\"v\":1,\"event\":\"marker\",\"nonce\":\"" + nonce + "\",\"observed_at_unix_ms\":" + observedAt + "}\n",
                StandardCharsets.UTF_8, StandardOpenOption.CREATE, StandardOpenOption.APPEND);
            recorded.add("marker");
            return true;
        } catch (IOException ignored) {
            // Missing output is the bounded failure signal; do not log exception details.
            return false;
        }
    }
}
