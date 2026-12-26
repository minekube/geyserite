import java.io.PrintWriter;
import java.lang.classfile.ClassFile;
import java.lang.classfile.ClassHierarchyResolver;
import java.lang.classfile.ClassTransform;
import java.lang.classfile.CodeBuilder;
import java.lang.classfile.CodeElement;
import java.lang.classfile.CodeTransform;
import java.lang.classfile.instruction.InvokeInstruction;
import java.lang.constant.ClassDesc;
import java.lang.constant.ConstantDescs;
import java.lang.constant.MethodTypeDesc;
import java.lang.instrument.ClassFileTransformer;
import java.lang.instrument.Instrumentation;
import java.nio.file.Path;
import java.security.ProtectionDomain;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.TreeMap;

/**
 * Remembers which methods of Geyser ran while it answered. An agent puts a note at the start of each of them, and lets
 * Geyser ask for a time that stands still until the oracle moves it on, no matter how busy this computer is.
 */
public class Covered {
    /** In nanoseconds, somewhere in the year 2026 */
    private static volatile long time = 1_780_000_000_000_000_000L;

    public static long currentTimeMillis() { return time / 1_000_000; }

    public static long nanoTime() { return time; }

    static void pass(int milliseconds) { time += milliseconds * 1_000_000L; }

    private static final List<String> METHODS = new ArrayList<>();
    private static volatile boolean[] ran = new boolean[60_000];

    public static void premain(String arguments, Instrumentation instrumentation) {
        instrumentation.addTransformer(new ClassFileTransformer() {
            @Override public byte[] transform(ClassLoader loader, String name, Class<?> type, ProtectionDomain domain, byte[] bytes) {
                if (name == null || !name.startsWith("org/geysermc/geyser/")) return null;
                try {
                    return noted(name, bytes, loader);
                } catch (Throwable error) {
                    System.err.println("no coverage of " + name + ": " + error);
                    return null;
                }
            }
        });
    }

    private static byte[] noted(String type, byte[] bytes, ClassLoader loader) {
        // It has to know which class extends which, without loading them now
        var hierarchy = ClassHierarchyResolver.ofResourceParsing(loader);
        ClassFile file = ClassFile.of(ClassFile.ClassHierarchyResolverOption.of(hierarchy));
        String name = type.substring(type.lastIndexOf('/') + 1);
        // Anonymous classes and the like belong to the file they are in
        String outer = name.contains("$") ? name.substring(0, name.indexOf('$')) : name;
        CodeTransform frozen = (code, element) -> {
            if (element instanceof InvokeInstruction call && call.owner().asInternalName().equals("java/lang/System") && Set.of("currentTimeMillis", "nanoTime").contains(call.name().stringValue())) {
                code.invokestatic(ClassDesc.of("Covered"), call.name().stringValue(), call.typeSymbol());
            } else {
                code.with(element);
            }
        };
        bytes = file.transformClass(file.parse(bytes), ClassTransform.transformingMethodBodies(frozen));
        return file.transformClass(file.parse(bytes), ClassTransform.transformingMethodBodies(
            // Lambdas and what the compiler adds are no methods that somebody has to port
            method -> !method.methodName().stringValue().contains("$") && !method.methodName().stringValue().equals("<clinit>"),
            CodeTransform.ofStateful(() -> new CodeTransform() {
                @Override public void atStart(CodeBuilder code) {
                    code.loadConstant(next(outer)).invokestatic(ClassDesc.of("Covered"), "ran", MethodTypeDesc.of(ConstantDescs.CD_void, ConstantDescs.CD_int));
                }
                @Override public void accept(CodeBuilder code, CodeElement element) { code.with(element); }
            })));
    }

    private static synchronized int next(String method) {
        METHODS.add(method);
        return METHODS.size() - 1;
    }

    public static void ran(int method) { ran[method] = true; }

    /** What ran until now was the start */
    static void begin() { ran = new boolean[ran.length]; }

    /** Class, methods that ran, methods that it has */
    static synchronized void write(Path file) throws Exception {
        var classes = new TreeMap<String, int[]>();
        for (int i = 0; i < METHODS.size(); i++) {
            int[] counts = classes.computeIfAbsent(METHODS.get(i), it -> new int[2]);
            if (ran[i]) counts[0]++;
            counts[1]++;
        }
        try (PrintWriter out = new PrintWriter(file.toFile())) {
            classes.forEach((name, counts) -> {
                if (counts[0] > 0) out.print(name + "\t" + counts[0] + "\t" + counts[1] + "\n");
            });
        }
    }
}
