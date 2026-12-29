package com.minekube.geyserite.velocity;

import com.google.inject.Inject;
import com.minekube.geyserite.Geyserite;
import com.minekube.geyserite.Host;
import com.minekube.geyserite.JavaServer;
import com.velocitypowered.api.command.CommandSource;
import com.velocitypowered.api.command.SimpleCommand;
import com.velocitypowered.api.event.Subscribe;
import com.velocitypowered.api.event.proxy.ListenerBoundEvent;
import com.velocitypowered.api.event.proxy.ProxyInitializeEvent;
import com.velocitypowered.api.event.proxy.ProxyShutdownEvent;
import com.velocitypowered.api.network.ListenerType;
import com.velocitypowered.api.plugin.annotation.DataDirectory;
import com.velocitypowered.api.proxy.ConsoleCommandSource;
import com.velocitypowered.api.proxy.ProxyServer;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;
import net.kyori.adventure.text.Component;
import org.slf4j.Logger;

/** For Velocity. The servers behind it need nothing. */
public final class GeyseriteVelocity implements SimpleCommand, Host {
    private final ProxyServer proxy;
    private final Logger logger;
    private final Path folder;
    private final Geyserite geyserite = new Geyserite(this);

    @Inject
    public GeyseriteVelocity(ProxyServer proxy, Logger logger, @DataDirectory Path folder) {
        this.proxy = proxy;
        this.logger = logger;
        this.folder = folder;
    }

    @Subscribe
    public void onInitialize(ProxyInitializeEvent event) {
        var commands = proxy.getCommandManager();
        commands.register(commands.metaBuilder("geyserite").plugin(this).build(), this);
    }

    /** Also when /velocity reload has changed the address. */
    @Subscribe
    public void onBound(ListenerBoundEvent event) {
        if (event.getListenerType() == ListenerType.MINECRAFT) {
            InetSocketAddress address = event.getAddress();
            String host = address.getAddress() == null ? address.getHostString() : address.getAddress().getHostAddress();
            geyserite.start(new JavaServer(host, address.getPort(), needsProxyProtocol()));
        }
    }

    @Subscribe
    public void onShutdown(ProxyShutdownEvent event) {
        geyserite.stop();
    }

    /** The API doesn't tell. An option in the command line counts more than the config. */
    private static boolean needsProxyProtocol() {
        Matcher option = Pattern.compile("\\s--haproxy[= ](true|false)\\b")
                .matcher(System.getProperty("sun.java.command", ""));
        if (option.find()) {
            return option.group(1).equals("true");
        }
        try (Stream<String> lines = Files.lines(Path.of("velocity.toml"))) {
            return lines.anyMatch(line -> line.matches("\\s*haproxy-protocol\\s*=\\s*true\\b.*"));
        } catch (IOException e) {
            return false;
        }
    }

    @Override
    public void execute(Invocation invocation) {
        CommandSource source = invocation.source();
        geyserite.command(invocation.arguments(), source instanceof ConsoleCommandSource,
                line -> source.sendMessage(Component.text(line)));
    }

    @Override
    public List<String> suggest(Invocation invocation) {
        return geyserite.suggest(invocation.arguments());
    }

    @Override
    public boolean hasPermission(Invocation invocation) {
        return invocation.source().hasPermission(Geyserite.PERMISSION);
    }

    @Override
    public Path folder() {
        return folder.toAbsolutePath();
    }

    @Override
    public Path geyserFolder() {
        return folder().resolveSibling("Geyser-Velocity");
    }

    @Override
    public boolean hasGeyser() {
        return proxy.getPluginManager().isLoaded("geyser");
    }

    @Override
    public Path floodgateFolder() {
        return proxy.getPluginManager().isLoaded("floodgate") ? folder().resolveSibling("floodgate") : null;
    }

    @Override
    public void log(Level level, String line) {
        switch (level) {
            case INFO -> logger.info("{}", line);
            case WARN -> logger.warn("{}", line);
            case ERROR -> logger.error("{}", line);
        }
    }
}
