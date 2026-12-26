import java.io.PrintWriter;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import org.cloudburstmc.protocol.bedrock.codec.BedrockCodec;
import org.cloudburstmc.protocol.bedrock.codec.EntityDataTypeMap;
import org.cloudburstmc.protocol.bedrock.data.ParticleType;
import org.cloudburstmc.protocol.bedrock.data.entity.EntityDataType;
import org.cloudburstmc.protocol.bedrock.data.entity.EntityDataTypes;
import org.cloudburstmc.protocol.common.util.TypeMap;

/**
 * Writes the ids that Cloudburst Protocol has in some versions: the type maps, and the packets with
 * who receives them. Each line has the entries that the same versions share.
 *
 * `bun run oracle bedrock-codec` in `tools/java-oracle` runs it. By hand, with the jars that
 * BedrockVectors needs:
 *   java -cp out:LIB TypeMaps OUT.tsv 924,944,975,1001,2168_hotfix4,2169,2193,2225,2259
 */
public class TypeMaps {
    static final List<String> MAPS = List.of("PARTICLE_TYPES", "LEVEL_EVENTS", "SOUND_EVENTS", "PLAYER_ABILITIES",
        "ENTITY_EVENTS", "ENTITY_FLAGS", "CONTAINER_SLOT_TYPES");

    /** Sorted by id */
    record Entry(int id, String name) implements Comparable<Entry> {
        public int compareTo(Entry other) {
            return id != other.id ? Integer.compare(id, other.id) : name.compareTo(other.name);
        }
    }

    static final Map<String, TreeMap<Entry, List<String>>> FOUND = new LinkedHashMap<>();

    public static void main(String[] args) throws Exception {
        for (String version : args[1].split(",")) {
            // A hotfix has the number of the version it fixes
            String number = version.split("_")[0];
            Class<?> codec = Class.forName("org.cloudburstmc.protocol.bedrock.codec.v" + number + ".Bedrock_v" + version);
            var particles = (TypeMap<ParticleType>) constant(codec, "PARTICLE_TYPES");
            for (String map : MAPS) {
                ((TypeMap<?>) constant(codec, map)).forEach((id, type) -> {
                    // Each particle is also a level event. We make these from the ids of the particles.
                    if (!map.equals("LEVEL_EVENTS") || !(type instanceof ParticleType)) add(map, number, id, type.toString());
                    else if (particles.getId((ParticleType) type) + 0x4000 != id) throw new IllegalStateException(type + " is level event " + id);
                });
            }
            var entityData = (EntityDataTypeMap) constant(codec, "ENTITY_DATA");
            for (Field field : EntityDataTypes.class.getFields()) {
                var definition = entityData.fromType((EntityDataType<?>) field.get(null));
                if (definition != null) add("ENTITY_DATA", number, definition.getId(), field.getName() + ":" + definition.getFormat());
            }
            BedrockCodec packets = (BedrockCodec) codec.getField("CODEC").get(null);
            for (int id = 0; id < 1024; id++) {
                var definition = packets.getPacketDefinition(id);
                if (definition != null) add("PACKETS", number, id, definition.getFactory().get().getClass().getSimpleName() + ":" + definition.getRecipient());
            }
        }
        try (PrintWriter out = new PrintWriter(args[0])) {
            FOUND.forEach((map, entries) -> {
                Map<List<String>, List<String>> lines = new LinkedHashMap<>();
                entries.forEach((entry, versions) -> lines.computeIfAbsent(versions, it -> new ArrayList<>()).add(entry.name + "=" + entry.id));
                lines.forEach((versions, names) -> out.println(map + "\t" + String.join(",", versions) + "\t" + String.join(" ", names)));
            });
        }
    }

    static void add(String map, String version, int id, String name) {
        FOUND.computeIfAbsent(map, it -> new TreeMap<>()).computeIfAbsent(new Entry(id, name), it -> new ArrayList<>()).add(version);
    }

    /** The one that this version uses, which is that of an older one if it has none of its own */
    static Object constant(Class<?> codec, String name) throws Exception {
        for (Class<?> type = codec; type != null; type = type.getSuperclass()) {
            for (Field field : type.getDeclaredFields()) {
                if (!field.getName().equals(name) || !Modifier.isStatic(field.getModifiers())) continue;
                field.setAccessible(true);
                return field.get(null);
            }
        }
        throw new IllegalStateException(codec.getSimpleName() + " has no " + name);
    }
}
