import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.buffer.Unpooled;
import it.unimi.dsi.fastutil.ints.IntArrayList;
import it.unimi.dsi.fastutil.longs.LongArrayList;
import java.awt.Color;
import java.io.PrintWriter;
import java.lang.reflect.Array;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.GenericArrayType;
import java.lang.reflect.Modifier;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.Type;
import java.lang.reflect.TypeVariable;
import java.lang.reflect.WildcardType;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.EnumMap;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.OptionalInt;
import java.util.Random;
import java.util.Set;
import java.util.UUID;
import java.util.function.IntFunction;
import org.cloudburstmc.math.vector.*;
import org.cloudburstmc.nbt.NbtList;
import org.cloudburstmc.nbt.NbtMap;
import org.cloudburstmc.nbt.NbtType;
import org.cloudburstmc.protocol.bedrock.codec.BedrockCodec;
import org.cloudburstmc.protocol.bedrock.codec.BedrockCodecHelper;
import org.cloudburstmc.protocol.bedrock.codec.BedrockPacketDefinition;
import org.cloudburstmc.protocol.bedrock.codec.BedrockPacketSerializer;
import org.cloudburstmc.protocol.bedrock.data.EncodingSettings;
import org.cloudburstmc.protocol.bedrock.data.GameRuleData;
import org.cloudburstmc.protocol.bedrock.data.definitions.*;
import org.cloudburstmc.protocol.bedrock.data.entity.*;
import org.cloudburstmc.protocol.bedrock.data.inventory.ItemData;
import org.cloudburstmc.protocol.bedrock.data.skin.ImageData;
import org.cloudburstmc.protocol.bedrock.data.inventory.crafting.CraftingDataType;
import org.cloudburstmc.protocol.bedrock.data.inventory.crafting.RecipeUnlockingRequirement;
import org.cloudburstmc.protocol.bedrock.data.inventory.crafting.recipe.*;
import org.cloudburstmc.protocol.bedrock.data.inventory.descriptor.ItemDescriptorWithCount;
import org.cloudburstmc.protocol.bedrock.packet.BedrockPacket;
import org.cloudburstmc.protocol.bedrock.packet.ClientboundPlayAudioContentPacket;
import org.cloudburstmc.protocol.bedrock.packet.PlaySoundPacket;
import org.cloudburstmc.protocol.common.Definition;
import org.cloudburstmc.protocol.common.DefinitionRegistry;
import org.cloudburstmc.protocol.common.NamedDefinition;
import org.cloudburstmc.protocol.common.util.OptionalBoolean;

/**
 * Writes what Cloudburst Protocol sends for random values of every packet of some versions. All
 * values are made up, nothing is captured.
 *
 * Each value goes through Java's own writer, reader and writer again, so only values that Java
 * itself understands are kept. With -Dwritten=true all that it writes and reads without an error are.
 *
 * Usage, with the bedrock-codec and common jars of the revision Geyser declares and their
 * dependencies in LIB:
 *   javac -cp LIB -d out BedrockVectors.java
 *   java [-DmaxBytes=600] [-Dfew=true] [-Dwritten=true] -cp out:LIB BedrockVectors BEDROCK_CODEC_JAR OUT.tsv COUNT 2168_hotfix4,2169,2193,2225,2259 [PACKET,...]
 *   CLOUDBURST_VECTORS=OUT.tsv cargo test -p bedrock-protocol-rs --test cloudburst
 */
public class BedrockVectors {
    static Random random;
    /** How often a value that is not marked as nullable is missing, of 100 */
    static int missing;
    static int maxBytes = Integer.getInteger("maxBytes", 600);
    /** The field that gets its value, as some lists take only recipes of one type */
    static String field = "";
    static final List<Class<?>> CLASSES = new ArrayList<>();
    static final Map<EntityDataType<?>, Type> ENTITY_DATA = new LinkedHashMap<>();

    public static void main(String[] args) throws Exception {
        int count = Integer.parseInt(args[2]);
        Set<String> only = args.length > 4 ? Set.of(args[4].split(",")) : Set.of();
        load(Path.of(args[0]));
        try (PrintWriter out = new PrintWriter(args[1])) {
            for (String version : args[3].split(",")) {
                BedrockCodec codec = (BedrockCodec) Class.forName("org.cloudburstmc.protocol.bedrock.codec.v" + version.split("_")[0] + ".Bedrock_v" + version).getField("CODEC").get(null);
                BedrockCodecHelper helper = helper(codec);
                for (int id = 0; id < 512; id++) {
                    var definition = (BedrockPacketDefinition<BedrockPacket>) codec.getPacketDefinition(id);
                    if (definition == null) continue;
                    String name = definition.getFactory().get().getClass().getSimpleName();
                    if (only.isEmpty() || only.contains(name)) vectors(out, version, name, definition, helper, count);
                }
            }
        }
    }

    /** Finds the classes to make values of */
    static void load(Path protocol) throws Exception {
        try (var jar = FileSystems.newFileSystem(protocol); var files = Files.walk(jar.getPath("/"))) {
            for (Path file : files.filter(f -> f.toString().endsWith(".class")).sorted().toList()) {
                String name = file.toString().substring(1).replace('/', '.').replace(".class", "");
                if (name.contains(".bedrock.data.") && !name.contains("package-info")) CLASSES.add(Class.forName(name));
            }
        }
        for (Field field : EntityDataTypes.class.getFields()) {
            ENTITY_DATA.put((EntityDataType<?>) field.get(null), ((ParameterizedType) field.getGenericType()).getActualTypeArguments()[0]);
        }
    }

    /** One that knows every number */
    static BedrockCodecHelper helper(BedrockCodec codec) {
        BedrockCodecHelper helper = codec.createHelper();
        helper.setItemDefinitions(registry(id -> new SimpleItemDefinition("minecraft:i" + id, id, false)));
        helper.setBlockDefinitions(registry(id -> new SimpleBlockDefinition("minecraft:b" + id, id, NbtMap.EMPTY)));
        helper.setCameraPresetDefinitions(registry(id -> new SimpleNamedDefinition("minecraft:c" + id, id)));
        helper.setEncodingSettings(EncodingSettings.UNLIMITED);
        return helper;
    }

    static <D extends Definition> DefinitionRegistry<D> registry(IntFunction<D> byId) {
        return new DefinitionRegistry<>() {
            public D getDefinition(int id) { return byId.apply(id); }
            public D getDefinition(String name) { return byId.apply(Integer.parseInt(name.substring("minecraft:x".length()))); }
            public boolean isRegistered(D definition) { return true; }
        };
    }

    static void vectors(PrintWriter out, String version, String name, BedrockPacketDefinition<BedrockPacket> definition, BedrockCodecHelper helper, int count) {
        // Every packet has its own numbers, so a change elsewhere does not move them
        random = Vectors.random(name);
        BedrockPacketSerializer<BedrockPacket> serializer = definition.getSerializer();
        Set<String> found = new LinkedHashSet<>();
        Throwable last = null;
        for (int attempt = 0; attempt < 2000 + count * 30 && found.size() < count; attempt++) {
            missing = attempt % 2 == 0 ? 0 : 4;
            try {
                BedrockPacket packet = definition.getFactory().get();
                fill(packet, 0);
                ByteBuf first = Unpooled.buffer();
                serializer.serialize(first, helper, packet);
                if (first.readableBytes() > maxBytes) continue;
                String hex = ByteBufUtil.hexDump(first);
                ByteBuf copy = first.copy();
                BedrockPacket read = definition.getFactory().get();
                // Java's reader expects one here
                if (read instanceof ClientboundPlayAudioContentPacket audio) audio.setPlaySound(new PlaySoundPacket());
                serializer.deserialize(copy, helper, read);
                if (Boolean.getBoolean("written")) {
                    found.add(hex);
                    continue;
                }
                if (copy.isReadable()) throw new IllegalStateException("left " + copy.readableBytes() + " of " + hex);
                ByteBuf second = Unpooled.buffer();
                serializer.serialize(second, helper, read);
                if (!ByteBufUtil.hexDump(second).equals(hex)) throw new IllegalStateException("differs " + hex + " " + ByteBufUtil.hexDump(second));
                found.add(hex);
            } catch (Throwable error) {
                last = error;
            }
        }
        for (String hex : found) out.println(version + "\t" + name + "\t" + definition.getId() + "\t" + hex);
        if (found.isEmpty() || Boolean.getBoolean("few") && found.size() < count) {
            System.err.println(found.size() + " of " + count + " " + version + " " + name + ": " + last);
            for (Throwable t = last; t != null; t = t.getCause()) if (t.getStackTrace().length > 0) System.err.println("    " + t + " at " + Arrays.stream(t.getStackTrace()).filter(e -> !e.getClassName().startsWith("java.")).limit(5).toList());
        }
    }

    static void fill(Object object, int depth) throws Exception {
        for (Class<?> type = object.getClass(); type != Object.class; type = type.getSuperclass()) {
            for (Field field : type.getDeclaredFields()) {
                if (Modifier.isStatic(field.getModifiers())) continue;
                field.setAccessible(true);
                if (depth == 0) BedrockVectors.field = field.getName();
                Object value = value(field.getGenericType(), nullable(field.getAnnotations()), depth);
                if (!Modifier.isFinal(field.getModifiers())) field.set(object, value);
                else if (value instanceof Collection<?> values) ((Collection<Object>) field.get(object)).addAll(values);
                else if (value instanceof Map<?, ?> values) ((Map<Object, Object>) field.get(object)).putAll(values);
            }
        }
    }

    static boolean nullable(java.lang.annotation.Annotation[] annotations) {
        return Arrays.stream(annotations).anyMatch(a -> a.annotationType().getSimpleName().equals("Nullable"));
    }

    static Object value(Type type, boolean nullable, int depth) throws Exception {
        boolean primitive = type instanceof Class<?> c && c.isPrimitive();
        return !primitive && random.nextInt(100) < (nullable ? 40 : missing) ? null : make(type, depth + 1);
    }

    static Object construct(Class<?> type, int depth) throws Exception {
        if (type.isEnum()) return pick(type.getEnumConstants());
        // Not with any size, that Java multiplies until it is something else
        if (type == ShapedRecipeData.class) return shaped(depth);
        for (Field field : type.getDeclaredFields()) {
            // Values that exist only once
            if (Modifier.isStatic(field.getModifiers()) && field.getName().equals("INSTANCE") && type.isAssignableFrom(field.getType())) {
                field.setAccessible(true);
                return field.get(null);
            }
        }
        Constructor<?>[] all = Arrays.stream(type.getDeclaredConstructors()).filter(c -> !c.isSynthetic())
            .sorted(java.util.Comparator.comparing(Constructor::toString)).toArray(Constructor[]::new);
        for (Constructor<?> constructor : all) {
            if (constructor.getParameterCount() > 0) continue;
            constructor.setAccessible(true);
            Object object = constructor.newInstance();
            fill(object, depth);
            return object;
        }
        Constructor<?> constructor = all[0];
        for (Constructor<?> other : all) if (other.getParameterCount() > constructor.getParameterCount()) constructor = other;
        if (random.nextInt(12) == 0) constructor = (Constructor<?>) pick(all);
        constructor.setAccessible(true);
        Type[] types = constructor.getGenericParameterTypes();
        Object[] values = new Object[types.length];
        for (int i = 0; i < values.length; i++) values[i] = value(types[i], nullable(constructor.getParameterAnnotations()[i]), depth);
        Object object = constructor.newInstance(values);
        for (Field field : type.getDeclaredFields()) {
            if (Modifier.isStatic(field.getModifiers()) || Modifier.isFinal(field.getModifiers())) continue;
            field.setAccessible(true);
            field.set(object, value(field.getGenericType(), nullable(field.getAnnotations()), depth));
        }
        return object;
    }

    static Object pick(Object[] values) { return values[random.nextInt(values.length)]; }

    static int count(int depth) { return depth > 12 ? 0 : random.nextInt(3); }

    static String text() {
        if (random.nextInt(12) == 0) return new UUID(random.nextLong(), random.nextLong()).toString();
        return (String) pick(new String[] {"", "a", "Steve", "x:y", "\u00e4\u20ac", "stone", "minecraft:stone", "1", "0.5"});
    }

    static int number() {
        return switch (random.nextInt(5)) {
            case 0 -> random.nextInt(4);
            case 1 -> random.nextInt(130);
            case 2 -> random.nextInt(100_000);
            case 3 -> random.nextInt();
            default -> -1 - random.nextInt(5);
        };
    }

    /** Finer than an eighth, as some packets have less in them and have to round */
    static float decimal() { return (random.nextInt(32000) - 16000) / 128f; }

    static NbtMap map() {
        var builder = NbtMap.builder();
        if (random.nextBoolean()) builder.putInt("i", number());
        if (random.nextInt(3) == 0) builder.putString("s", text());
        if (random.nextInt(4) == 0) builder.putList("l", NbtType.DOUBLE, 1.5, -2.0);
        if (random.nextInt(4) == 0) builder.putCompound("c", NbtMap.builder().putByte("b", (byte) 1).build());
        return builder.build();
    }

    static ItemData item(int depth) throws Exception {
        if (random.nextInt(4) == 0) return ItemData.AIR;
        int id = 1 + random.nextInt(1000);
        boolean net = random.nextBoolean();
        return ItemData.builder().definition(new SimpleItemDefinition("minecraft:i" + id, id, false)).count(1 + random.nextInt(64)).damage(random.nextInt(300))
            .tag(random.nextBoolean() ? null : map()).canPlace((String[]) make(String[].class, depth)).canBreak((String[]) make(String[].class, depth))
            .blockDefinition(random.nextBoolean() ? block() : null).usingNetId(net).netId(net ? 1 + random.nextInt(500) : 0).build();
    }

    static ShapedRecipeData shaped(int depth) throws Exception {
        int width = 1 + random.nextInt(2), height = 1 + random.nextInt(2);
        List<ItemDescriptorWithCount> ingredients = new ArrayList<>();
        for (int i = width * height; i > 0; i--) ingredients.add((ItemDescriptorWithCount) make(ItemDescriptorWithCount.class, depth));
        CraftingDataType type = field.contains("Chemistry") ? CraftingDataType.SHAPED_CHEMISTRY : CraftingDataType.SHAPED;
        return ShapedRecipeData.of(type, text(), width, height, ingredients, List.of(item(depth)), new UUID(random.nextLong(), random.nextLong()), text(), number(), number(),
            random.nextBoolean(), (RecipeUnlockingRequirement) make(RecipeUnlockingRequirement.class, depth));
    }

    static ShapelessRecipeData shapeless(int depth) throws Exception {
        List<ItemDescriptorWithCount> ingredients = new ArrayList<>();
        for (int i = random.nextInt(3); i > 0; i--) ingredients.add((ItemDescriptorWithCount) make(ItemDescriptorWithCount.class, depth));
        CraftingDataType type = field.contains("Chemistry") ? CraftingDataType.SHAPELESS_CHEMISTRY : field.contains("User") ? CraftingDataType.SHULKER_BOX : CraftingDataType.SHAPELESS;
        return ShapelessRecipeData.of(type, text(), ingredients, List.of(item(depth)), new UUID(random.nextLong(), random.nextLong()), text(), number(), number(),
            (RecipeUnlockingRequirement) make(RecipeUnlockingRequirement.class, depth));
    }

    static BlockDefinition block() {
        int id = random.nextInt(20_000);
        return new SimpleBlockDefinition("minecraft:b" + id, id, NbtMap.EMPTY);
    }

    static Object make(Type type, int depth) throws Exception {
        if (depth > 30) throw new IllegalStateException("too deep");
        if (type instanceof WildcardType wildcard) return make(wildcard.getUpperBounds()[0], depth);
        if (type instanceof TypeVariable<?> variable) return make(variable.getBounds()[0], depth);
        if (type instanceof GenericArrayType array) return array(raw(array.getGenericComponentType()), array.getGenericComponentType(), depth);
        Type[] arguments = type instanceof ParameterizedType parameterized ? parameterized.getActualTypeArguments() : new Type[0];
        Class<?> raw = raw(type);

        if (raw == int.class || raw == Integer.class) return number();
        if (raw == long.class || raw == Long.class) return random.nextBoolean() ? (long) number() : random.nextLong();
        if (raw == short.class || raw == Short.class) return (short) number();
        if (raw == byte.class || raw == Byte.class) return (byte) number();
        if (raw == boolean.class || raw == Boolean.class) return random.nextBoolean();
        if (raw == float.class || raw == Float.class) return decimal();
        if (raw == double.class || raw == Double.class) return (double) decimal();
        if (raw == String.class || raw == CharSequence.class) return text();
        if (raw == UUID.class) return new UUID(random.nextLong(), random.nextLong());
        if (raw == NbtMap.class) return map();
        if (raw == NbtList.class) return random.nextBoolean() ? new NbtList<>(NbtType.COMPOUND, List.of()) : new NbtList<>(NbtType.COMPOUND, map(), map());
        if (raw == Object.class) return switch (random.nextInt(5)) { case 0 -> number(); case 1 -> text(); case 2 -> random.nextBoolean(); case 3 -> (double) decimal(); default -> map(); };
        if (raw == Color.class) return new Color(random.nextInt(), random.nextBoolean());
        if (raw == Vector2f.class) return Vector2f.from(decimal(), decimal());
        if (raw == Vector3f.class) return Vector3f.from(decimal(), decimal(), decimal());
        if (raw == Vector2i.class) return Vector2i.from(number(), number());
        if (raw == Vector3i.class) return Vector3i.from(random.nextInt(60_000_000) - 30_000_000, random.nextInt(400) - (random.nextBoolean() ? 64 : 0), random.nextInt(60_000_000) - 30_000_000);
        if (raw == OptionalInt.class) return random.nextBoolean() ? OptionalInt.empty() : OptionalInt.of(number());
        if (raw == OptionalBoolean.class) return switch (random.nextInt(3)) { case 0 -> OptionalBoolean.empty(); case 1 -> OptionalBoolean.of(true); default -> OptionalBoolean.of(false); };
        if (raw == Optional.class) return random.nextBoolean() ? Optional.empty() : Optional.of(make(arguments[0], depth + 1));
        if (raw == org.cloudburstmc.protocol.common.util.index.Indexable.class) {
            Object value = make(arguments[0], depth + 1);
            if (value instanceof List list) return new org.cloudburstmc.protocol.common.util.index.UnindexedList<>(list);
            if (!(value instanceof Map)) return new org.cloudburstmc.protocol.common.util.index.Unindexed<>(value);
        }
        if (raw == ByteBuf.class) { byte[] bytes = new byte[random.nextInt(20)]; random.nextBytes(bytes); return Unpooled.wrappedBuffer(bytes); }
        if (raw == ItemData.class) return item(depth);
        if (raw == ShapedRecipeData.class) return shaped(depth);
        if (raw == ShapelessRecipeData.class) return shapeless(depth);
        if (raw == BlockDefinition.class || raw == Definition.class) return block();
        if (raw == ItemDefinition.class || raw == SimpleItemDefinition.class) {
            int id = random.nextInt(1000);
            return new SimpleItemDefinition("minecraft:i" + id, id, (org.cloudburstmc.protocol.bedrock.data.inventory.ItemVersion) make(org.cloudburstmc.protocol.bedrock.data.inventory.ItemVersion.class, depth), random.nextBoolean(), map());
        }
        if (raw == NamedDefinition.class) { int id = random.nextInt(50); return new SimpleNamedDefinition("minecraft:c" + id, id); }
        if (raw == GameRuleData.class) {
            Object value = switch (random.nextInt(3)) { case 0 -> random.nextBoolean(); case 1 -> number(); default -> decimal(); };
            return new GameRuleData<>(text(), random.nextBoolean(), value);
        }
        if (raw == ImageData.class) {
            if (random.nextInt(3) == 0) return ImageData.EMPTY;
            byte[] image = new byte[64 * 32 * 4];
            Arrays.fill(image, (byte) random.nextInt());
            return ImageData.of(64, 32, image);
        }
        if (raw == EntityDataMap.class) {
            EntityDataMap map = new EntityDataMap();
            for (int i = random.nextInt(4); i > 0; i--) {
                var entry = (Map.Entry<EntityDataType<?>, Type>) pick(ENTITY_DATA.entrySet().toArray());
                map.put(entry.getKey(), make(entry.getValue(), depth + 1));
            }
            return map;
        }
        if (raw == EnumMap.class) {
            EnumMap<EntityFlag, Boolean> flags = new EnumMap<>(EntityFlag.class);
            for (int i = random.nextInt(6); i > 0; i--) flags.put((EntityFlag) pick(EntityFlag.values()), random.nextBoolean());
            return flags;
        }
        if (it.unimi.dsi.fastutil.ints.IntList.class.isAssignableFrom(raw)) { var list = new IntArrayList(); for (int i = count(depth); i > 0; i--) list.add(number()); return list; }
        if (it.unimi.dsi.fastutil.longs.LongList.class.isAssignableFrom(raw)) { var list = new LongArrayList(); for (int i = count(depth); i > 0; i--) list.add(random.nextLong()); return list; }
        if (raw.isArray()) return array(raw.getComponentType(), raw.getComponentType(), depth);
        if (Set.class.isAssignableFrom(raw)) {
            Set<Object> set = new LinkedHashSet<>();
            for (int i = random.nextInt(4); i > 0; i--) set.add(make(arguments[0], depth + 1));
            // Java writes sets of enums in the order of the enum
            if (!set.isEmpty() && set.iterator().next() instanceof Enum<?>) return java.util.EnumSet.copyOf((Set) set);
            return set;
        }
        if (Collection.class.isAssignableFrom(raw)) {
            List<Object> list = new ArrayList<>();
            for (int i = random.nextInt(8) == 0 && depth < 5 ? 5 : count(depth); i > 0; i--) list.add(make(arguments[0], depth + 1));
            return list;
        }
        if (raw == it.unimi.dsi.fastutil.ints.IntObjectPair.class) return it.unimi.dsi.fastutil.ints.IntObjectPair.of(number(), make(arguments[0], depth + 1));
        if (raw == it.unimi.dsi.fastutil.longs.Long2ObjectMap.class) {
            var map = new it.unimi.dsi.fastutil.longs.Long2ObjectLinkedOpenHashMap<Object>();
            for (int i = count(depth); i > 0; i--) map.put(random.nextLong(), make(arguments[0], depth + 1));
            return map;
        }
        if (Map.class.isAssignableFrom(raw)) {
            Map<Object, Object> map = raw == it.unimi.dsi.fastutil.objects.Object2IntMap.class ? (Map) new it.unimi.dsi.fastutil.objects.Object2IntOpenHashMap<Object>() : new LinkedHashMap<>();
            if (random.nextBoolean()) map.put(make(arguments[0], depth + 1), make(arguments.length > 1 ? arguments[1] : Integer.class, depth + 1));
            return map;
        }
        Class<?>[] known = CLASSES.stream().filter(c -> raw.isAssignableFrom(c) && !raw.isEnum() && !c.isInterface() && !Modifier.isAbstract(c.getModifiers()) && !c.isAnonymousClass()).toArray(Class[]::new);
        if (type instanceof ParameterizedType) {
            Class<?>[] exact = Arrays.stream(known).filter(c -> Arrays.asList(c.getGenericInterfaces()).contains(type)).toArray(Class[]::new);
            if (exact.length > 0) known = exact;
        }
        boolean open = raw.isInterface() || Modifier.isAbstract(raw.getModifiers()) && !raw.isEnum();
        if (open || known.length > 1) {
            if (known.length == 0) throw new IllegalStateException("nothing implements " + raw);
            return construct((Class<?>) pick(known), depth);
        }
        return construct(raw, depth);
    }

    static Object array(Class<?> raw, Type component, int depth) throws Exception {
        Object values = Array.newInstance(raw, random.nextInt(6) == 0 ? 4 : count(depth));
        for (int i = 0; i < Array.getLength(values); i++) Array.set(values, i, make(component, depth + 1));
        return values;
    }

    static Class<?> raw(Type type) {
        return type instanceof ParameterizedType parameterized ? (Class<?>) parameterized.getRawType() : (Class<?>) type;
    }
}
