package com.minekube.geyserite.paper;

import com.minekube.geyserite.Geyserite;
import com.minekube.geyserite.Host;
import com.minekube.geyserite.JavaServer;
import com.minekube.geyserite.Yaml;
import java.nio.file.Path;
import java.util.List;
import java.util.logging.Logger;
import org.bukkit.command.Command;
import org.bukkit.command.CommandSender;
import org.bukkit.command.ConsoleCommandSender;
import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.server.ServerLoadEvent;
import org.bukkit.plugin.Plugin;
import org.bukkit.plugin.java.JavaPlugin;

/** For Paper, Folia and what is made from them. */
public final class GeyseritePaper extends JavaPlugin implements Listener, Host {
    private final Geyserite geyserite = new Geyserite(this);

    @Override
    public void onEnable() {
        getServer().getPluginManager().registerEvents(this, this);
    }

    /** After a start and after a /reload, which disables the plugin before. */
    @EventHandler
    public void onLoad(ServerLoadEvent event) {
        Yaml paper = Yaml.read(Path.of("config", "paper-global.yml"));
        String proxy = paper.isOn("proxies.velocity.enabled")
                ? "Velocity"
                : Yaml.read(Path.of("spigot.yml")).isOn("settings.bungeecord") ? "BungeeCord" : null;
        if (proxy != null) {
            geyserite.refuse("This server only takes players from " + proxy + ", so Geyserite has to be installed there and"
                    + " not here. For Velocity there is geyserite-velocity.jar.");
            return;
        }
        geyserite.start(new JavaServer(
                getServer().getIp(), getServer().getPort(), paper.isOn("proxies.proxy-protocol")));
    }

    @Override
    public void onDisable() {
        geyserite.stop();
    }

    @Override
    public boolean onCommand(CommandSender sender, Command command, String label, String[] words) {
        geyserite.command(words, sender instanceof ConsoleCommandSender, sender::sendMessage);
        return true;
    }

    @Override
    public List<String> onTabComplete(CommandSender sender, Command command, String label, String[] words) {
        return geyserite.suggest(words);
    }

    @Override
    public Path folder() {
        return getDataFolder().toPath().toAbsolutePath();
    }

    @Override
    public Path geyserFolder() {
        return folder().resolveSibling("Geyser-Spigot");
    }

    @Override
    public boolean hasGeyser() {
        return getServer().getPluginManager().getPlugin("Geyser-Spigot") != null;
    }

    @Override
    public Path floodgateFolder() {
        Plugin floodgate = getServer().getPluginManager().getPlugin("floodgate");
        return floodgate == null ? null : floodgate.getDataFolder().toPath().toAbsolutePath();
    }

    @Override
    public void log(Level level, String line) {
        Logger logger = getLogger();
        switch (level) {
            case INFO -> logger.info(line);
            case WARN -> logger.warning(line);
            case ERROR -> logger.severe(line);
        }
    }
}
