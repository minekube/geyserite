package com.minekube.geyserite.e2e;

import static io.papermc.paper.registry.data.dialog.action.DialogAction.customClick;
import static net.kyori.adventure.text.Component.text;

import io.papermc.paper.connection.PlayerConfigurationConnection;
import io.papermc.paper.dialog.Dialog;
import io.papermc.paper.event.connection.configuration.AsyncPlayerConnectionConfigureEvent;
import io.papermc.paper.event.connection.configuration.PlayerCodeOfConductSendEvent;
import io.papermc.paper.event.player.PlayerCustomClickEvent;
import io.papermc.paper.registry.data.dialog.ActionButton;
import io.papermc.paper.registry.data.dialog.DialogBase;
import io.papermc.paper.registry.data.dialog.type.DialogType;
import java.net.URI;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import net.kyori.adventure.audience.Audience;
import net.kyori.adventure.key.Key;
import net.kyori.adventure.resource.ResourcePackInfo;
import net.kyori.adventure.resource.ResourcePackRequest;
import org.bukkit.command.Command;
import org.bukkit.command.CommandSender;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.plugin.java.JavaPlugin;
import org.geysermc.cumulus.form.CustomForm;
import org.geysermc.cumulus.form.ModalForm;
import org.geysermc.cumulus.form.SimpleForm;
import org.geysermc.cumulus.form.util.FormBuilder;
import org.geysermc.cumulus.util.FormImage;
import org.geysermc.floodgate.api.FloodgateApi;

/** Does what only a plugin can do, when the console asks for it, and remembers what came back. */
public final class LivePlugin extends JavaPlugin implements Listener {
    /** Nobody listens there, so whoever tries to download the pack fails. */
    private static final URI NOWHERE = URI.create("http://127.0.0.1:9/pack.zip");
    private static final UUID PACK = new UUID(0, 1);

    /** What players get the next time they join, before they are in the game */
    private final Map<String, String> conducts = new ConcurrentHashMap<>();
    private final Map<String, Boolean> packs = new ConcurrentHashMap<>();
    private final Map<String, CountDownLatch> dialogs = new ConcurrentHashMap<>();
    /** What each player answered */
    private final Map<String, List<String>> answers = new ConcurrentHashMap<>();

    @Override
    public void onEnable() {
        getServer().getPluginManager().registerEvents(this, this);
    }

    @Override
    public boolean onCommand(CommandSender sender, Command command, String label, String[] arguments) {
        String name = arguments[1];
        String[] rest = Arrays.copyOfRange(arguments, 2, arguments.length);
        Player player = getServer().getPlayerExact(name);
        FloodgateApi floodgate = FloodgateApi.getInstance();
        switch (arguments[0]) {
            case "answers" -> ((Audience) sender).sendMessage(text(String.join(", ", answers.getOrDefault(name, List.of("nothing")))));
            case "forget" -> {
                answers.remove(name);
                conducts.remove(name);
                packs.remove(name);
                dialogs.remove(name);
            }
            case "conduct" -> conducts.put(name, String.join(" ", rest));
            case "dialog" -> dialogs.put(name, new CountDownLatch(1));
            case "pack" -> {
                boolean required = rest[0].equals("required");
                if (player == null) {
                    packs.put(name, required);
                } else {
                    sendPack(player, name, required);
                }
            }
            case "remove-packs" -> player.clearResourcePacks();
            case "form" -> floodgate.sendForm(player.getUniqueId(), form(name, rest[0]));
            case "close-form" -> floodgate.closeForm(player.getUniqueId());
            case "transfer" -> floodgate.transferPlayer(player.getUniqueId(), rest[0], Integer.parseInt(rest[1]));
            // The time, which has the id 10
            case "packet" -> floodgate.unsafe().sendPacket(player.getUniqueId(), 10, new byte[] {Byte.parseByte(rest[0])});
            default -> throw new IllegalArgumentException(arguments[0]);
        }
        return true;
    }

    private void answered(String name, String answer) {
        answers.computeIfAbsent(name, it -> new CopyOnWriteArrayList<>()).add(answer);
    }

    private CountDownLatch sendPack(Audience audience, String name, boolean required) {
        CountDownLatch done = new CountDownLatch(1);
        audience.sendResourcePacks(ResourcePackRequest.resourcePackRequest()
            .packs(ResourcePackInfo.resourcePackInfo(PACK, NOWHERE, "0".repeat(40)))
            .required(required)
            .prompt(text("Please take our pack"))
            .callback((pack, status, player) -> {
                answered(name, status.name());
                if (!status.intermediate()) {
                    done.countDown();
                }
            }));
        return done;
    }

    @EventHandler
    public void onCodeOfConduct(PlayerCodeOfConductSendEvent event) {
        PlayerConfigurationConnection connection = (PlayerConfigurationConnection) event.getConnection();
        event.setCodeOfConduct(conducts.get(connection.getProfile().getName()));
    }

    /** The player gets into the game when this returns. */
    @EventHandler
    public void onConfigure(AsyncPlayerConnectionConfigureEvent event) throws InterruptedException {
        Audience audience = event.getConnection().getAudience();
        String name = event.getConnection().getProfile().getName();
        Boolean required = packs.remove(name);
        if (required != null && !sendPack(audience, name, required).await(20, TimeUnit.SECONDS)) {
            answered(name, "TIMEOUT");
        }
        CountDownLatch answer = dialogs.get(name);
        if (answer != null) {
            audience.showDialog(Dialog.create(dialog -> dialog.empty()
                .base(DialogBase.builder(text("Ready?")).build())
                .type(DialogType.confirmation(button("Yes"), button("No")))));
            if (!answer.await(20, TimeUnit.SECONDS)) {
                answered(name, "TIMEOUT");
            }
            dialogs.remove(name);
        }
    }

    private static ActionButton button(String label) {
        return ActionButton.builder(text(label)).action(customClick(Key.key("e2e", label.toLowerCase()), null)).build();
    }

    @EventHandler
    public void onClick(PlayerCustomClickEvent event) {
        if (event.getCommonConnection() instanceof PlayerConfigurationConnection connection) {
            String name = connection.getProfile().getName();
            answered(name, event.getIdentifier().asString());
            dialogs.get(name).countDown();
        }
    }

    private FormBuilder<?, ?, ?> form(String name, String kind) {
        FormBuilder<?, ?, ?> form = switch (kind) {
            case "simple" -> SimpleForm.builder().title("Where to?").content("Take your pick")
                .button("Spawn", FormImage.Type.PATH, "textures/ui/World")
                .button("Arena")
                .validResultHandler(it -> answered(name, it.clickedButtonId() + " " + it.clickedButton().text()));
            case "modal" -> ModalForm.builder().title("Leave?").content("Your things stay here")
                .button1("Leave").button2("Stay")
                .validResultHandler(it -> answered(name, it.clickedButtonId() + " " + it.clickedButtonText()));
            case "custom" -> CustomForm.builder().title("Your house")
                .label("Tell us about it")
                .input("Name", "My house", "House")
                .toggle("Visitors", true)
                .slider("Rooms", 1, 9, 1, 3)
                .stepSlider("Size", "small", "medium", "large")
                .dropdown("Color", "red", "green", "blue")
                .validResultHandler(it -> answered(name, it.asInput() + " " + it.asToggle() + " " + it.asSlider()
                    + " " + it.asStepSlider() + " " + it.asDropdown()));
            default -> throw new IllegalArgumentException(kind);
        };
        return form
            .closedResultHandler(() -> answered(name, "closed"))
            .invalidResultHandler(it -> answered(name, "invalid: " + it.errorMessage()));
    }
}
