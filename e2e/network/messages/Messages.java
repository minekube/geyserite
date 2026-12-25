import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import org.bukkit.command.Command;
import org.bukkit.command.CommandSender;
import org.bukkit.entity.Player;
import org.bukkit.plugin.java.JavaPlugin;
import org.bukkit.plugin.messaging.PluginMessageListener;

public final class Messages extends JavaPlugin implements PluginMessageListener {
    private static final List<String> CHANNELS =
        List.of("floodgate:form", "floodgate:transfer", "floodgate:packet", "bungeecord:main");
    private final Map<String, List<String>> received = new ConcurrentHashMap<>();

    @Override
    public void onEnable() {
        for (String channel : CHANNELS) {
            getServer().getMessenger().registerOutgoingPluginChannel(this, channel);
            getServer().getMessenger().registerIncomingPluginChannel(this, channel, this);
        }
    }

    @Override
    public boolean onCommand(CommandSender sender, Command command, String label, String[] arguments) {
        if (command.getName().equals("received-messages")) {
            // The oldest ones are gone after this
            sender.sendMessage("Received: " + received.remove(arguments[0]));
            return true;
        }
        Player player = getServer().getPlayerExact(arguments[0]);
        if (player == null) {
            sender.sendMessage("No player was found");
        } else if (!player.getListeningPluginChannels().contains(arguments[1])) {
            // Bukkit would say nothing and send nothing
            sender.sendMessage("The player only listens to " + player.getListeningPluginChannels());
        } else {
            player.sendPluginMessage(this, arguments[1], HexFormat.of().parseHex(arguments[2]));
            sender.sendMessage("Sent");
        }
        return true;
    }

    @Override
    public void onPluginMessageReceived(String channel, Player player, byte[] message) {
        received.computeIfAbsent(player.getName(), name -> new ArrayList<>())
            .add(channel + "=" + HexFormat.of().formatHex(message));
    }
}
