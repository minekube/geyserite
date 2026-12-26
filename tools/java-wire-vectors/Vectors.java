import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.buffer.Unpooled;
import it.unimi.dsi.fastutil.ints.IntArrayList;
import it.unimi.dsi.fastutil.ints.IntList;
import it.unimi.dsi.fastutil.objects.Object2IntOpenHashMap;
import java.io.PrintWriter;
import java.lang.reflect.AnnotatedType;
import java.lang.reflect.Array;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.GenericArrayType;
import java.lang.reflect.Modifier;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.Type;
import java.lang.reflect.TypeVariable;
import java.lang.reflect.WildcardType;
import java.math.BigInteger;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyFactory;
import java.security.spec.RSAPublicKeySpec;
import java.security.spec.X509EncodedKeySpec;
import java.util.ArrayList;
import java.util.BitSet;
import java.util.EnumSet;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.OptionalInt;
import java.util.Random;
import java.util.Set;
import java.util.TreeMap;
import java.util.UUID;
import net.kyori.adventure.key.Key;
import net.kyori.adventure.text.BlockNBTComponent;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.event.ClickEvent;
import net.kyori.adventure.text.event.HoverEvent;
import net.kyori.adventure.text.format.NamedTextColor;
import net.kyori.adventure.text.format.ShadowColor;
import net.kyori.adventure.text.format.Style;
import net.kyori.adventure.text.format.TextColor;
import net.kyori.adventure.text.format.TextDecoration;
import net.kyori.adventure.text.object.ObjectContents;
import org.cloudburstmc.math.vector.*;
import org.cloudburstmc.math.imaginary.Quaternionf;
import org.cloudburstmc.nbt.NbtList;
import org.cloudburstmc.nbt.NbtMap;
import org.cloudburstmc.nbt.NbtType;
import org.geysermc.mcprotocollib.auth.GameProfile;
import org.geysermc.mcprotocollib.network.packet.Packet;
import org.geysermc.mcprotocollib.network.codec.PacketDefinition;
import org.geysermc.mcprotocollib.network.packet.PacketRegistry;
import org.geysermc.mcprotocollib.protocol.codec.MinecraftCodec;
import org.geysermc.mcprotocollib.protocol.codec.MinecraftTypes;
import org.geysermc.mcprotocollib.protocol.data.DefaultComponentSerializer;
import org.geysermc.mcprotocollib.protocol.data.ProtocolState;
import org.geysermc.mcprotocollib.protocol.data.game.Holder;
import org.geysermc.mcprotocollib.protocol.data.game.entity.metadata.EntityMetadata;
import org.geysermc.mcprotocollib.protocol.data.game.entity.metadata.MetadataType;
import org.geysermc.mcprotocollib.protocol.data.game.entity.metadata.MetadataTypes;
import org.geysermc.mcprotocollib.protocol.data.game.item.ItemStack;
import org.geysermc.mcprotocollib.protocol.data.game.item.component.*;

/**
 * Writes what MCProtocolLib sends for random values of every data component, every metadata type,
 * every packet and for text components. All values are made up, nothing is captured.
 *
 * Each value goes through Java's own writer, reader and writer again, so only values that Java
 * itself understands are kept. ClientboundTransferPacket is missing, as its writer in Java forgets
 * the properties.
 *
 * Usage, with the classes of the pinned MCProtocolLib and its dependencies in LIB:
 *   javac -cp LIB -d out Vectors.java
 *   java -cp out:LIB Vectors MCPROTOCOLLIB_CLASSES_OR_JAR crates/geyserite-protocol-java/tests/data/java_26.4.1.txt [COUNT]
 */
public class Vectors {
    static int perType = 3;
    static final int MAX_BYTES = 400;
    static Random random;
    static final List<Class<?>> CLASSES = new ArrayList<>();
    static final Map<DataComponentType<?>, Type> COMPONENTS = new LinkedHashMap<>();
    static final Map<MetadataType<?>, Type> METADATA = new LinkedHashMap<>();

    interface Reader { Object read(ByteBuf in) throws Exception; }
    interface Writer { void write(ByteBuf out, Object value) throws Exception; }
    interface Maker { Object make() throws Exception; }

    public static void main(String[] args) throws Exception {
        if (args.length > 2) perType = Integer.parseInt(args[2]);
        load(Path.of(args[0]));
        try (PrintWriter out = new PrintWriter(args[1])) {
            for (var entry : COMPONENTS.entrySet()) {
                DataComponentType<Object> type = (DataComponentType<Object>) entry.getKey();
                vectors(out, "component " + type.getId() + " " + type.getKey().asString(),
                    () -> make(entry.getValue(), Map.of(), 0),
                    (buf, value) -> type.writeDataComponent(buf, value),
                    buf -> type.readDataComponent(buf).getValue());
            }
            for (var entry : METADATA.entrySet()) {
                MetadataType<Object> type = (MetadataType<Object>) entry.getKey();
                vectors(out, "metadata " + type.getId() + " " + type.getId(),
                    () -> make(entry.getValue(), Map.of(), 0),
                    (buf, value) -> type.writeMetadata(buf, value),
                    buf -> type.readMetadata(buf, 0).getValue());
            }
            texts(out);
            for (ProtocolState state : ProtocolState.values()) {
                PacketRegistry registry = MinecraftCodec.CODEC.getCodec(state);
                for (String side : List.of("clientbound", "serverbound")) {
                    Field field = PacketRegistry.class.getDeclaredField(side);
                    field.setAccessible(true);
                    Map<Integer, PacketDefinition<?>> packets = new TreeMap<>((Map<Integer, PacketDefinition<?>>) field.get(registry));
                    for (var entry : packets.entrySet()) {
                        PacketDefinition<Packet> definition = (PacketDefinition<Packet>) entry.getValue();
                        vectors(out, state.name().toLowerCase() + "-" + side + " " + entry.getKey() + " " + definition.getPacketClass().getSimpleName(),
                            () -> definition.getPacketClass().getSimpleName().matches("ClientboundDelimiterPacket|ClientboundLowDiskSpaceWarningPacket")
                                ? definition.newInstance(Unpooled.EMPTY_BUFFER) : construct(definition.getPacketClass(), Map.of(), 0),
                            (buf, value) -> definition.getSerializer().serialize(buf, (Packet) value),
                            definition::newInstance);
                    }
                }
            }
        }
    }

    /** The same numbers for the same name each time, and others with -Dseed */
    static Random random(String name) {
        return new Random(name.hashCode() + Long.getLong("seed", 0) * 1_000_003);
    }

    /** The classes of MCProtocolLib, in a directory or a jar */
    static void load(Path classes) throws Exception {
        if (Files.isRegularFile(classes)) {
            try (var jar = FileSystems.newFileSystem(classes)) {
                load(jar.getPath("/"));
            }
            return;
        }
        try (var files = Files.walk(classes.resolve("org/geysermc/mcprotocollib"))) {
            for (Path file : files.filter(f -> f.toString().endsWith(".class")).sorted().toList()) {
                String name = classes.relativize(file).toString().replace('/', '.').replace(".class", "");
                if (name.contains(".protocol.data.") && !name.contains("package-info")) {
                    CLASSES.add(Class.forName(name));
                }
            }
        }
        fields(DataComponentTypes.class, DataComponentType.class, COMPONENTS);
        fields(MetadataTypes.class, MetadataType.class, METADATA);
    }

    static void fields(Class<?> holder, Class<?> kind, Map types) throws Exception {
        for (Field field : holder.getFields()) {
            if (!kind.isAssignableFrom(field.getType())) continue;
            Type type = field.getGenericType();
            Type value = type instanceof ParameterizedType parameterized ? parameterized.getActualTypeArguments()[0]
                : field.getType().getSimpleName().startsWith("Boolean") ? Boolean.class
                : field.getType().getSimpleName().startsWith("Byte") ? Byte.class
                : field.getType().getSimpleName().startsWith("Long") ? Long.class
                : field.getType().getSimpleName().startsWith("Float") ? Float.class
                : field.getType().getSimpleName().startsWith("OptionalInt") ? OptionalInt.class
                : Integer.class;
            types.put(field.get(null), value);
        }
    }

    static void vectors(PrintWriter out, String name, Maker maker, Writer writer, Reader reader) {
        // Every name has its own numbers, so a change elsewhere does not move them
        random = random(name.substring(name.lastIndexOf(' ')));
        Set<String> found = new LinkedHashSet<>();
        Throwable last = null;
        for (int attempt = 0; attempt < 3000 && found.size() < perType; attempt++) {
            try {
                ByteBuf first = Unpooled.buffer();
                writer.write(first, maker.make());
                if (first.readableBytes() > MAX_BYTES) continue;
                String hex = ByteBufUtil.hexDump(first);
                ByteBuf copy = first.copy();
                Object read = reader.read(copy);
                if (copy.isReadable()) throw new IllegalStateException("left " + copy.readableBytes() + " of " + hex);
                ByteBuf second = Unpooled.buffer();
                writer.write(second, read);
                if (!ByteBufUtil.hexDump(second).equals(hex)) throw new IllegalStateException("differs " + hex + " " + ByteBufUtil.hexDump(second));
                found.add(hex);
            } catch (Throwable error) {
                last = error;
            }
        }
        for (String hex : found) out.println(name + " " + (hex.isEmpty() ? "-" : hex));
        if (found.isEmpty()) {
            System.err.println("NONE " + name + ": " + last);
            for (Throwable t = last; t != null; t = t.getCause()) if (t.getStackTrace().length > 0) System.err.println("    " + t + " at " + t.getStackTrace()[0]);
        }
    }

    /** The tag of a component, then what Gson makes of it after it was read again */
    static void texts(PrintWriter out) {
        random = random("texts");
        var nbt = DefaultComponentSerializer.nbt();
        var gson = DefaultComponentSerializer.get();
        for (int i = 0; i < 50 * perType; i++) {
            Component component = rich(0);
            ByteBuf buf = Unpooled.buffer();
            MinecraftTypes.writeComponent(buf, component);
            String hex = ByteBufUtil.hexDump(buf);
            out.println("text " + i + " component " + hex + " " + gson.serialize(MinecraftTypes.readComponent(buf)));
        }
    }

    static Component rich(int depth) {
        Component base = switch (random.nextInt(11)) {
            case 0 -> Component.translatable("a.b", random.nextBoolean() ? "fallback" : null);
            case 1 -> Component.translatable("a.c").arguments(depth < 3 ? rich(depth + 1) : Component.text("x"), Component.text("y"));
            case 2 -> Component.keybind("key.jump");
            case 3 -> Component.score("name", "objective");
            case 4 -> Component.selector("@a", random.nextBoolean() ? Component.text("; ") : null);
            case 5 -> Component.blockNBT("a.b", random.nextBoolean(), BlockNBTComponent.Pos.fromString(random.nextBoolean() ? "~1 ~2 ~0" : "1 2 3"));
            case 6 -> Component.entityNBT("a", "@s").interpret(random.nextBoolean());
            case 7 -> Component.storageNBT("a", Key.key("b:c")).separator(random.nextBoolean() ? Component.text("-") : null);
            case 8 -> Component.object(random.nextBoolean() ? ObjectContents.sprite(Key.key("a:b"), Key.key("c:d")) : ObjectContents.playerHead("Steve"));
            default -> Component.text(text());
        };
        Style.Builder style = Style.style();
        if (random.nextInt(3) == 0) style.color(random.nextBoolean() ? NamedTextColor.GOLD : TextColor.color(random.nextInt(0x1000000)));
        for (TextDecoration decoration : TextDecoration.values()) if (random.nextInt(6) == 0) style.decoration(decoration, random.nextBoolean());
        if (random.nextInt(6) == 0) style.insertion("insert");
        if (random.nextInt(6) == 0) style.font(Key.key("minecraft:alt"));
        if (random.nextInt(6) == 0) style.shadowColor(ShadowColor.shadowColor(random.nextInt()));
        if (random.nextInt(3) == 0) style.clickEvent(switch (random.nextInt(6)) {
            case 0 -> ClickEvent.openUrl("https://example.org");
            case 1 -> ClickEvent.runCommand("/a");
            case 2 -> ClickEvent.suggestCommand("/b");
            case 3 -> ClickEvent.changePage(3);
            case 4 -> ClickEvent.copyToClipboard("c");
            default -> ClickEvent.custom(Key.key("a:b"));
        });
        if (random.nextInt(3) == 0) style.hoverEvent(switch (random.nextInt(3)) {
            case 0 -> HoverEvent.showText(depth < 3 ? rich(depth + 1) : Component.text("h"));
            case 1 -> HoverEvent.showItem(Key.key("stone"), 1 + random.nextInt(2));
            default -> HoverEvent.showEntity(Key.key("cow"), uuid(), random.nextBoolean() ? Component.text("Bob") : null);
        });
        base = base.style(style.build());
        for (int i = depth < 3 ? random.nextInt(3) : 0; i > 0; i--) base = base.append(rich(depth + 1));
        return base;
    }

    static Object construct(Class<?> type, Map<TypeVariable<?>, Type> variables, int depth) throws Exception {
        if (type.isEnum()) return pick(type.getEnumConstants());
        Constructor<?>[] all = java.util.Arrays.stream(type.getDeclaredConstructors())
            .filter(c -> !(c.getParameterCount() == 1 && c.getParameterTypes()[0] == ByteBuf.class))
            .filter(c -> !c.isSynthetic())
            // Java has them in no order
            .sorted(java.util.Comparator.comparing(Constructor::toString)).toArray(Constructor[]::new);
        if (all.length == 0) {
            // Values without a public way to make them, like singletons
            for (Field field : type.getDeclaredFields()) {
                if (Modifier.isStatic(field.getModifiers()) && field.getType() == type) {
                    field.setAccessible(true);
                    return field.get(null);
                }
            }
            throw new IllegalStateException("no constructor: " + type);
        }
        Constructor<?> constructor = all[0];
        for (Constructor<?> other : all) if (other.getParameterCount() > constructor.getParameterCount()) constructor = other;
        // Sometimes another one, packets have constructors for their actions
        if (random.nextInt(3) == 0) constructor = (Constructor<?>) pick(all);
        constructor.setAccessible(true);
        AnnotatedType[] types = constructor.getAnnotatedParameterTypes();
        Object[] values = new Object[types.length];
        for (int i = 0; i < values.length; i++) {
            boolean nullable = java.util.Arrays.stream(types[i].getAnnotations()).anyMatch(a -> a.annotationType().getSimpleName().equals("Nullable"));
            boolean primitive = types[i].getType() instanceof Class<?> c && c.isPrimitive();
            values[i] = !primitive && random.nextInt(nullable ? 2 : 40) == 0 ? null : make(types[i].getType(), variables, depth + 1);
        }
        return constructor.newInstance(values);
    }

    static Object pick(Object[] values) { return values[random.nextInt(values.length)]; }

    /** Where packets are about blocks near the player and about items that exist, if somebody wants that */
    static boolean near;

    /** One of only a few if somebody wants packets that are about the same thing */
    static UUID[] uuids = {};

    static UUID uuid() { return uuids.length > 0 ? (UUID) pick(uuids) : new UUID(random.nextLong(), random.nextLong()); }

    static int count(int depth) { return depth > 5 ? 0 : random.nextInt(3); }

    static String text() { return (String) pick(new String[] {"", "a", "Steve", "x:y", "\u00e4\u20ac", "stone", "minecraft:stone"}); }

    static int number() {
        return switch (random.nextInt(4)) {
            case 0 -> random.nextInt(4);
            case 1 -> random.nextInt(130);
            case 2 -> random.nextInt(100_000);
            default -> -1 - random.nextInt(5);
        };
    }

    static Component component() {
        return switch (random.nextInt(4)) {
            case 0 -> Component.text(text());
            case 1 -> Component.text("red", NamedTextColor.RED);
            case 2 -> Component.translatable("a.b", Component.text("c"));
            default -> Component.text("a").append(Component.text("b"));
        };
    }

    static NbtMap map() {
        var builder = NbtMap.builder();
        if (random.nextBoolean()) builder.putInt("i", number());
        if (random.nextBoolean()) builder.putString("s", text());
        if (random.nextInt(3) == 0) builder.putList("l", NbtType.DOUBLE, 1.5, -2.0);
        if (random.nextInt(3) == 0) builder.putCompound("c", NbtMap.builder().putByte("b", (byte) 1).build());
        return builder.build();
    }

    static Object make(Type type, Map<TypeVariable<?>, Type> variables, int depth) throws Exception {
        if (depth > 12) throw new IllegalStateException("too deep");
        if (type instanceof TypeVariable<?> variable) return make(variables.getOrDefault(variable, Object.class), variables, depth);
        if (type instanceof WildcardType wildcard) return make(wildcard.getUpperBounds()[0], variables, depth);
        if (type instanceof GenericArrayType array) {
            Object values = Array.newInstance(raw(array.getGenericComponentType(), variables), count(depth));
            for (int i = 0; i < Array.getLength(values); i++) Array.set(values, i, make(array.getGenericComponentType(), variables, depth + 1));
            return values;
        }
        Type[] arguments = {};
        Class<?> raw;
        if (type instanceof ParameterizedType parameterized) {
            raw = (Class<?>) parameterized.getRawType();
            arguments = parameterized.getActualTypeArguments().clone();
            for (int i = 0; i < arguments.length; i++) if (arguments[i] instanceof TypeVariable<?> v) arguments[i] = variables.getOrDefault(v, Object.class);
        } else {
            raw = (Class<?>) type;
        }

        if (raw == int.class || raw == Integer.class) return number();
        if (raw == long.class || raw == Long.class) return random.nextBoolean() ? (long) number() : random.nextLong();
        if (raw == short.class || raw == Short.class) return (short) number();
        if (raw == byte.class || raw == Byte.class) return (byte) number();
        if (raw == boolean.class || raw == Boolean.class) return random.nextBoolean();
        if (raw == float.class || raw == Float.class) return (random.nextInt(32000) - 16000) / 128f;
        if (raw == double.class || raw == Double.class) return (random.nextInt(32000) - 16000) / 128d;
        if (raw == String.class) return text();
        if (raw == Key.class) return Key.key("minecraft", (String) pick(new String[] {"stone", "a/b", "overworld"}));
        if (raw == Component.class) return component();
        if (raw == UUID.class) return uuid();
        if (raw == NbtMap.class) return map();
        if (raw == NbtList.class) return random.nextBoolean() ? new NbtList<>(NbtType.STRING, "minecraft:stick") : new NbtList<>(NbtType.STRING, "a:b", "a:c");
        if (raw == Object.class) return switch (random.nextInt(4)) { case 0 -> number(); case 1 -> text(); case 2 -> new NbtList<>(NbtType.INT, 1, 2); default -> map(); };
        if (raw == BitSet.class) { byte[] bytes = new byte[count(depth)]; random.nextBytes(bytes); return BitSet.valueOf(bytes); }
        if (raw == byte[].class) { byte[] bytes = new byte[(Integer) pick(new Integer[] {0, 3, 8, 32, 256})]; random.nextBytes(bytes); return bytes; }
        if (raw == int[].class) return new int[] {number(), number()};
        if (raw == long[].class) return new long[] {random.nextLong(), number()};
        if (raw == ItemStack.class && near) return new ItemStack(1 + random.nextInt(1400), 1 + random.nextInt(64), (DataComponents) make(DataComponents.class, variables, depth + 1));
        if (raw == Vector3i.class && near) return Vector3i.from(random.nextInt(6) - 2, 62 + random.nextInt(5), random.nextInt(6) - 2);
        if (raw == Vector3i.class) return Vector3i.from(random.nextInt(60_000_000) - 30_000_000, random.nextInt(4000) - 2000, random.nextInt(60_000_000) - 30_000_000);
        if (raw == Vector3f.class) return Vector3f.from((Float) make(float.class, variables, depth), (Float) make(float.class, variables, depth), (Float) make(float.class, variables, depth));
        if (raw == Vector3d.class) return Vector3d.from((Double) make(double.class, variables, depth), (Double) make(double.class, variables, depth), (Double) make(double.class, variables, depth));
        if (raw == Vector2f.class) return Vector2f.from((Float) make(float.class, variables, depth), (Float) make(float.class, variables, depth));
        if (raw == Quaternionf.class) return Quaternionf.from(0.5f, -0.25f, 0.125f, (Float) make(float.class, variables, depth));
        if (raw == OptionalInt.class) return random.nextBoolean() ? OptionalInt.empty() : OptionalInt.of(random.nextInt(1000));
        if (raw == Optional.class) return random.nextBoolean() ? Optional.empty() : Optional.of(make(arguments[0], variables, depth + 1));
        if (raw == IntList.class) { IntList list = new IntArrayList(); for (int i = count(depth); i > 0; i--) list.add(random.nextInt(300)); return list; }
        if (raw == java.time.Instant.class) return java.time.Instant.ofEpochMilli(random.nextInt());
        if (raw == java.util.regex.Pattern.class) return java.util.regex.Pattern.compile("[a-z]+");
        if (raw == java.security.PublicKey.class) {
            if (random.nextBoolean()) {
                BigInteger modulus = new BigInteger(1023, random).setBit(1023).setBit(0);
                return KeyFactory.getInstance("RSA").generatePublic(new RSAPublicKeySpec(modulus, BigInteger.valueOf(65537)));
            }
            byte[] key = new byte[32];
            random.nextBytes(key);
            key[31] &= 0x7F;
            byte[] encoded = ByteBufUtil.decodeHexDump("302a300506032b656e032100" + ByteBufUtil.hexDump(key));
            return KeyFactory.getInstance("X25519").generatePublic(new X509EncodedKeySpec(encoded));
        }
        if (raw == GameProfile.class) {
            GameProfile profile = new GameProfile(uuid(), "Steve");
            if (random.nextBoolean()) profile.setProperties(List.of(new GameProfile.Property("textures", "abc", random.nextBoolean() ? "def" : null)));
            return profile;
        }
        if (raw == Holder.class) return random.nextBoolean() ? Holder.ofId(random.nextInt(200)) : Holder.ofCustom(make(arguments[0], variables, depth + 1));
        if (raw == DataComponentType.class) return pick(COMPONENTS.keySet().toArray());
        if (raw == DataComponents.class) {
            // At most one of each, as Java keeps them in no order
            DataComponents components = new DataComponents(new LinkedHashMap<>());
            if (depth < 8 && random.nextBoolean()) {
                var entry = (Map.Entry<DataComponentType<?>, Type>) pick(COMPONENTS.entrySet().toArray());
                components.put((DataComponentType<Object>) entry.getKey(), make(entry.getValue(), Map.of(), depth + 1));
            }
            if (random.nextInt(3) == 0) components.put((DataComponentType<Object>) pick(COMPONENTS.keySet().toArray()), null);
            return components.getDataComponents().isEmpty() ? null : components;
        }
        if (raw == EntityMetadata.class) {
            var entry = (Map.Entry<MetadataType<?>, Type>) pick(METADATA.entrySet().toArray());
            MetadataType<Object> kind = (MetadataType<Object>) entry.getKey();
            Object value = make(entry.getValue(), Map.of(), depth + 1);
            return kind.getMetadataFactory().create(random.nextInt(50), kind, value);
        }
        if (raw == EnumSet.class) {
            EnumSet set = EnumSet.noneOf((Class) arguments[0]);
            for (Object value : ((Class<?>) arguments[0]).getEnumConstants()) if (random.nextBoolean()) set.add(value);
            return set;
        }
        if (raw == Object2IntOpenHashMap.class || raw == it.unimi.dsi.fastutil.objects.Object2IntMap.class) {
            var map = new Object2IntOpenHashMap<Object>();
            if (random.nextBoolean()) map.put(make(arguments[0], variables, depth + 1), number());
            return map;
        }
        if (raw == it.unimi.dsi.fastutil.ints.Int2ObjectMap.class) {
            var map = new it.unimi.dsi.fastutil.ints.Int2ObjectLinkedOpenHashMap<Object>();
            if (random.nextBoolean()) map.put(random.nextInt(40), make(arguments[0], variables, depth + 1));
            return map;
        }
        if (raw == it.unimi.dsi.fastutil.ints.Int2IntMap.class) {
            var map = new it.unimi.dsi.fastutil.ints.Int2IntOpenHashMap();
            if (random.nextBoolean()) map.put(random.nextInt(40), random.nextInt(40));
            return map;
        }
        if (List.class == raw || java.util.Collection.class == raw) {
            List<Object> list = new ArrayList<>();
            for (int i = random.nextInt(6) == 0 ? 4 : count(depth); i > 0; i--) list.add(make(arguments[0], variables, depth + 1));
            return list;
        }
        if (Set.class == raw) {
            Set<Object> set = new LinkedHashSet<>();
            if (count(depth) > 0) set.add(make(arguments[0], variables, depth + 1));
            return set;
        }
        if (Map.class == raw) {
            Map<Object, Object> map = new LinkedHashMap<>();
            if (count(depth) > 0) map.put(make(arguments[0], variables, depth + 1), make(arguments[1], variables, depth + 1));
            return map;
        }
        if (raw.isArray()) {
            Object values = Array.newInstance(raw.getComponentType(), random.nextInt(3) == 0 ? 4 : count(depth));
            for (int i = 0; i < Array.getLength(values); i++) Array.set(values, i, make(raw.getComponentType(), variables, depth + 1));
            return values;
        }
        Map<TypeVariable<?>, Type> inner = new HashMap<>(variables);
        for (int i = 0; i < arguments.length; i++) inner.put(raw.getTypeParameters()[i], arguments[i]);
        if (raw.isInterface() || Modifier.isAbstract(raw.getModifiers()) && !raw.isEnum()) {
            Class<?>[] known = CLASSES.stream().filter(c -> raw.isAssignableFrom(c) && !c.isInterface() && !Modifier.isAbstract(c.getModifiers()) && !c.isAnonymousClass()).toArray(Class[]::new);
            if (known.length == 0) throw new IllegalStateException("nothing implements " + raw);
            return construct((Class<?>) pick(known), inner, depth);
        }
        return construct(raw, inner, depth);
    }

    static Class<?> raw(Type type, Map<TypeVariable<?>, Type> variables) {
        if (type instanceof ParameterizedType parameterized) return (Class<?>) parameterized.getRawType();
        if (type instanceof TypeVariable<?> variable) return raw(variables.getOrDefault(variable, Object.class), variables);
        return (Class<?>) type;
    }
}
