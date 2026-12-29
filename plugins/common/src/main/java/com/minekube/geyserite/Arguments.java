package com.minekube.geyserite;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Properties;
import java.util.TreeSet;

/**
 * What the program is started with. Everything comes from the config, except for what the server knows better: where it
 * listens, and whether it has Floodgate. It decides like the plugin of Geyser, in {@code GeyserImpl.startInstance}.
 *
 * @param port where Bedrock players join
 * @param warnings what the owner of the server should know
 */
record Arguments(List<String> list, String port, List<String> warnings) {
    private static final String DEFAULT_PORT = "19132";
    /** The ports that hosts set, and their addresses. The program doesn't know what "server" means there. */
    private static final List<String> OWN_PROPERTIES = List.of("geyserUdpPort", "geyserUdpAddress");

    static Arguments of(
            Host host, JavaServer server, Yaml config, Options options, Properties system, Map<String, String> variables)
            throws Problem {
        if (server.address().startsWith("unix:")) {
            throw new Problem("The server listens on a Unix socket, which Geyserite cannot connect to. Set \"server-ip\" to"
                    + " an IP address, or leave it empty.");
        }
        List<String> list = new ArrayList<>();
        List<String> warnings = new ArrayList<>();
        list.add("--stop-with-input");
        for (String name : new TreeSet<>(system.stringPropertyNames())) {
            // Hosts and owners set them for Geyser
            if (name.toLowerCase(Locale.ROOT).startsWith("geyser") && !OWN_PROPERTIES.contains(name)) {
                list.add("-D" + name + "=" + system.getProperty(name));
            }
        }
        list.add("--java.address=" + server.address());
        list.add("--java.port=" + server.port());
        list.add("--java.forward-hostname=true");
        if (server.needsProxyProtocol()) {
            list.add("--advanced.java.use-haproxy-protocol=true");
        }
        addLogin(list, host, config, variables);

        String address = first(system.getProperty("geyserUdpAddress"), system.getProperty("pluginUdpAddress"));
        if (address.equals("server")) {
            list.add("--bedrock.address=" + server.address());
        } else if (!address.isEmpty()) {
            list.add("--bedrock.address=" + address);
        }
        String given = first(system.getProperty("geyserUdpPort"), system.getProperty("pluginUdpPort"));
        if (given.equals("-1")) {
            throw new Problem("This host has turned off UDP for this server, which Bedrock players need. Ask the host.");
        }
        boolean clones = options.cloneRemotePort()
                || config.isOn("bedrock.clone-remote-port")
                || "true".equalsIgnoreCase(variables.get("GEYSER_BEDROCK_CLONE_REMOTE_PORT"));
        String port;
        if (given.equals("server") || (given.isEmpty() && clones)) {
            port = String.valueOf(server.port());
        } else {
            port = given;
        }
        if (port.isEmpty()) {
            port = first(number(variables.get("GEYSER_BEDROCK_PORT")), config.get("bedrock.port", DEFAULT_PORT));
        } else {
            list.add("--bedrock.port=" + port);
        }
        String transport = first(
                system.getProperty("geyserTransport"),
                variables.get("GEYSER_BEDROCK_TRANSPORT"),
                config.get("bedrock.transport", ""));
        if (!given.isEmpty() && !transport.equalsIgnoreCase("both") && first(system.getProperty("geyserWebrtcPort")).isEmpty()) {
            // The host opens only this port for UDP
            list.add("--bedrock.webrtc-port=0");
        }
        String signaling = first(system.getProperty("geyserSignalingPort"), variables.get("GEYSER_SIGNALING_PORT"), port);
        if (signaling.equals(String.valueOf(server.port()))) {
            list.add("--bedrock.signaling.mode=nxs");
            warnings.add("Bedrock players join on port " + signaling + ", where the Java server already uses TCP. So they can"
                    + " only find this server through the external signaling service at "
                    + config.get("bedrock.signaling.nxs.endpoint", "https://agent.warden.cloud") + ". With another \"port\""
                    + " under \"bedrock\" in config.yml, nobody else is needed.");
        }
        return new Arguments(List.copyOf(list), port, List.copyOf(warnings));
    }

    private static void addLogin(List<String> list, Host host, Yaml config, Map<String, String> variables)
            throws Problem {
        Path floodgate = host.floodgateFolder();
        if (floodgate == null) {
            String configured = first(
                    variables.get("GEYSER_JAVA_AUTH_TYPE"),
                    // Before version 5 of the config, it was in another section
                    config.get("java.auth-type", config.get("remote.auth-type", "")));
            if (configured.equalsIgnoreCase("floodgate")) {
                throw new Problem("\"auth-type\" in config.yml is \"floodgate\", but Floodgate is not installed here. Install"
                        + " it from https://geysermc.org/download, or set \"auth-type\" to \"online\".");
            }
            return;
        }
        Path key = floodgate.resolve("key.pem").toAbsolutePath();
        if (!Files.isRegularFile(key)) {
            throw new Problem("Floodgate is installed, but its key " + key + " is not there. Floodgate makes it when it"
                    + " starts, so look for an error of Floodgate above.");
        }
        list.add("--java.auth-type=floodgate");
        list.add("--advanced.floodgate-key-file=" + key);
    }

    private static String first(String... values) {
        for (String value : values) {
            if (value != null && !value.isBlank()) {
                return value.strip();
            }
        }
        return "";
    }

    /** Kubernetes sets some of these variables to an address if there is a service called geyser. */
    private static String number(String value) {
        return value != null && value.matches("\\d+") ? value : null;
    }
}
