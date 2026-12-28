import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;

/**
 * Asks Java which texts are links for it: `new URI(text)` throws, or it doesn't. Needs nothing of Geyser.
 *
 * Usage: java Links.java <file> <count of random texts>, with -Dseed=<n> for others
 *
 * Each line of the file is + or - and the text as JSON.
 */
public class Links {
    static final String[] CHOSEN = {
        // Usual ones, and what isn't one
        "", "a", "example.com", "https://example.com", "https://example.com/", "https://example.com/?a=b#c", "http://example.com:8080/a/b",
        "http://user:password@example.com/", "mailto:java-net@www.example.com", "news:comp.lang.java", "urn:isbn:096139210x", "file:///~/calendar",
        "../../demo/b/index.html", "sample/a/index.html#28", "https://example.com/a b", "https://", "100%", " ", " https://a.b", "https://a.b ", "https://a.b\n",
        // Schemes and opaque ones
        ":", "::", ":a", "a:", "a:b", "A1+-.:x", "1a:b", "+a:b", "-a:b", ".a:b", "a_b:c", "a&b:c", "a;b:c", "a@b:c", "a%41:b", "%41:b", "\u00e9:b", "a\u00e9:b",
        "a b:c", "a/b:c", "a?b:c", "a#b:c", "a:#", "a:#b", "a:b#", "a:b#c", "a:b#c#d", "a:?", "a:?b", "a:b?c", "a:[", "a:]", "a:b[", "a:b]", "a:%41", "a:%",
        "a:%4", "a:\\", "a:b\"", "a:\u00e9", "a:\u00a0", "a::", "a:b:c", "a:@", "a:b/c", "a: b",
        // Paths
        "/", "/a", "a/", "a//b", "///", "////", "a:/", "a:/b", "a:/b:c", "/a:b", "/a@b", "/a;b=c,d&e+f$g", "/-_.!~*'()", "/[", "/]", "/a[b]", "a[b", "a]b", "/{", "/}",
        "/|", "/\\", "/^", "/`", "/<", "/>", "/\"", "/\0", "/\t", "/\u001f", "/\u007f", "/%41", "/%4", "/%", "/%zz", "/%4g", "/%g4", "/%aF%Fa", "/%%4141",
        "/%\u0664\u0661", "/%\uff14\uff11", "/a%20b",
        // Queries and fragments
        "?", "??", "?a", "?a?b", "?/", "?[]", "?{", "?%", "?%41", "?%4", "? ", "?\u00e9", "?\u3000", "a?b/c:d@e", "#", "##", "#a", "#a#b", "#?", "#/", "#[]", "#%", "#%4G", "#%41",
        "# ", "#\u00e9", "#\u2028", "?#", "?#?", "/#", "/?", "/?#", "a?#",
        // Authorities, which are names of a registry if they aren't a server
        "//", "//a", "//?", "//#", "//?a", "//#a", "a://", "a:///", "a:////", "a://?", "a://#", "a://?a", "a://#a", "a:///?a", "//a?", "//a#", "//@", "//@a", "//a@", "//a@b",
        "//a@b@c", "//a:b@c:1", "//:", "//:1", "//:@", "//a:", "//a:1", "//a:b", "//a:1:1", "//a:-1", "//a:2147483648", "//a_b", "//a_b:1", "//a_b:x", "//-a", "//a-",
        "//a.", "//a..", "//.a", "//.", "//a.1", "//1.a", "//a.-b", "//%41", "//%", "//%4", "//a%", "//a%20b", "//a%zz@b", "//a%25@b", "//a b", "//a\\b", "//a^", "//a@^",
        "//a:^", "//a:1^", "//a\"", "//{a}", "//\u00e9", "//a.\u00e9", "//a\u00a0", "//a\u200b.b", "//a!$&'()*+,;=~", "//a/b", "//a/[", "//a/ ", "//a/%", "//a?[]", "//a#[]",
        "//a/b:c", "///[", "///a b",
        // IPv4
        "//1", "//1.2", "//1.2.3", "//1.2.3.4", "//1.2.3.4.", "//1.2.3.4.5", "//1.2.3.4a", "//256.1.1.1", "//0001.2.3.4", "//1.2.3.4:80", "//1.2.3.4:", "//1.2.3.4:a",
        "//a@1.2.3.4", "//1.2.3.4@1.2.3.4",
        // IPv6
        "//[::]", "//[::1]", "//[1::]", "//[a::F]", "//[1:2:3:4:5:6:7:8]", "//[1:2:3:4:5:6:7]", "//[1:2:3:4:5:6:7:8:9]", "//[1:2:3:4:5:6:7::]", "//[1:2:3:4:5:6:7:8::]",
        "//[::2:3:4:5:6:7:8]", "//[::1:2:3:4:5:6:7:8]", "//[1::3:4:5:6:7:8]", "//[1:2:3:4::5:6:7:8]", "//[1:2:3:4:5:6::7]", "//[1:2:3:4:5:6:7::8]", "//[::1::]",
        "//[1::2::3]", "//[:::]", "//[1:::2]", "//[:1]", "//[1:]", "//[:]", "//[]", "//[", "//]", "//[1]", "//[g]", "//[::g]", "//[12345::]", "//[00001::]", "//[0001::]",
        "//[::12345]", "//[v1.a]", "//[ ::1]", "//[::1 ]", "//[\u0661::]", "//[FEDC:BA98:7654:3210:FEDC:BA98:7654:3210]",
        "//[::1.2.3.4]", "//[::FFFF:129.144.52.38]", "//[1:2:3:4:5:6:1.2.3.4]", "//[1:2:3:4:5:1.2.3.4]", "//[1:2:3:4:5:6:7:1.2.3.4]", "//[1::1.2.3.4]",
        "//[1:2:3:4:5::1.2.3.4]", "//[1:2:3:4:5:6::1.2.3.4]", "//[::1:2:3:4:5:1.2.3.4]", "//[::1:2:3:4:5:6:1.2.3.4]", "//[1.2.3.4]", "//[1.2.3.4::]", "//[1.2.3.4::1]",
        "//[::1.2.3.4:5]", "//[::1.2.3]", "//[::1.2.3.4.5]", "//[::1.2.3.4.]", "//[::.1.2.3.4]", "//[::1..3.4]", "//[::255.255.255.255]", "//[::256.2.3.4]", "//[::1.2.3.256]",
        "//[::0001.2.3.4]", "//[::1.2.3.0000000000000000000255]", "//[::1.2.3.4294967297]", "//[::1.2.3.a]", "//[::1.2.3.+4]", "//[::1.2.3.\u0664]",
        // Their scopes, ports, users and what is around them
        "//[::1%1]", "//[::1%eth0]", "//[::1%25eth0]", "//[::1%_.a]", "//[::%a]", "//[::%0]", "//[1:2:3:4:5:6:7:8%a]", "//[::1.2.3.4%a]", "//[::1%]", "//[::1%%]", "//[::1%a%b]", "//[::1%a-b]",
        "//[::1%a~]", "//[::1%\u00e9]", "//[::1%a/b]", "//[::1%a:b]", "//[::1%a?b]", "//[%a]", "//[%]", "//[::1]:", "//[::1]:0", "//[::1]:80", "//[::1]:65536", "//[::1]:2147483647",
        "//[::1]:2147483648", "//[::1]:00000000000000000080", "//[::1]:99999999999999999999", "//[::1]:-1", "//[::1]:+1", "//[::1]:80a", "//[::1]:a", "//[::1]:1:1", "//[::1]:\u0661",
        "//[::1]:1/a", "//[::1]/", "//[::1]/a", "//[::1]/[", "//[::1]?", "//[::1]?[", "//[::1]#", "//[::1]#[", "//[::1]a", "//[::1].", "//[::1]%41", "//[::1]]", "//[[::1]]",
        "//[::1", "//::1]", "//::1", "//a[::1]", "//a:[::1]", "//a@[::1]", "//a:b@[::1]:1", "//@[::1]", "//:@[::1]", "//a@b@[::1]", "//a%41@[::1]", "//a%4@[::1]", "//a b@[::1]",
        "//\u00e9@[::1]", "//\u00a0@[::1]", "//a^@[::1]", "//a[@[::1]", "//[::1]@a", "//[::1]@[::1]", "//a@[::1]@b", "//a/@[::1]", "http://[::1]", "a:/[::1]", "a:[::1]", "[::1]",
        // Characters outside of ASCII: letters, controls, spaces, and those that look like nothing
        "\u00e9", "\ud83d\ude00", "\ud83d\ude00:a", "//\ud83d\ude00", "?\ud83d\ude00#\ud83d\ude00", "\u0080", "\u0085", "\u009f", "\u00a0", "\u00ad", "\u1680", "\u180e", "\u2000",
        "\u200a", "\u200b", "\u200e", "\u2028", "\u2029", "\u202f", "\u205f", "\u2060", "\u3000", "\ufeff", "\ue000", "\ufffd", "\uffff", "\udb40\udc20", "\udbff\udfff", "\u0378",
    };

    /** What random texts are made of. Most have something that is special for one of the parts. */
    static final String[] PARTS = {
        "a", "b", "g", "Z", "0", "1", "9", "a", "1", ":", ":", "/", "/", "//", "?", "#", "@", "[", "]", "%", "::", ".", ".", "-", "_", "+", "!", "~", "*", "'", "(", ")", ";", ",", "$", "&", "=",
        "%41", "%fF", "%4", "%zz", " ", "\"", "<", ">", "\\", "^", "`", "{", "|", "}", "\0", "\t", "\n", "\u001f", "\u007f", "\u0080", "\u0085", "\u009f", "\u00a0", "\u1680", "\u2003", "\u200b", "\u2028",
        "\u202f", "\u3000", "\ufeff", "\u00e9", "\u0661", "\uff11", "\uffff", "\ud83d\ude00", "\udb40\udc20",
        "http:", "a://", "example.com", "1.2.3.4", "255", "256", "000", "2147483647", "2147483648", "[::1]", "[::", "%eth0", "%25", "1:2:3:4:5:6:7:8", "ffff:", "12345",
    };

    static Random random;

    static String any(String... of) { return of[random.nextInt(of.length)]; }
    static boolean one(int in) { return random.nextInt(in) == 0; }

    static String some(int most, String... of) {
        StringBuilder text = new StringBuilder();
        for (int i = random.nextInt(most + 1); i > 0; i--) text.append(one(12) ? any(PARTS) : any(of));
        return text.toString();
    }

    /** Characters that are legal nearly everywhere */
    static String word(int most) { return some(most, "a", "b", "Z", "0", "7", "-", "_", ".", "~", "!", "$", "&", "'", "(", ")", "*", "+", ",", ";", "=", "%41", "%c3%A9", "\u00e9", "\ud83d\ude00", "\ufeff"); }
    static String number() { return one(3) ? any("0", "00", "0255", "255", "256", "257", "999", "1000", "2147483647", "2147483648", "4294967296", "") : "" + random.nextInt(300); }
    static String ipv4() {
        StringJoiner text = new StringJoiner(".");
        for (int i = one(8) ? random.nextInt(7) : 4; i > 0; i--) text.add(one(6) ? number() : "" + random.nextInt(256));
        return text.toString();
    }
    static String groups(int count) {
        StringJoiner text = new StringJoiner(":");
        for (int i = 0; i < count; i++) text.add(one(40) ? any("", "12345", "g", "00000", "1.2") : Integer.toHexString(random.nextInt(1 << 4 * (1 + random.nextInt(4)))));
        return text.toString();
    }
    static String ipv6() {
        int before = random.nextInt(9), after = one(3) ? random.nextInt(9) : Math.max(0, 7 - before - random.nextInt(3));
        String end = one(3) ? ipv4() : "";
        String text = one(3) ? groups(end.isEmpty() ? 7 + random.nextInt(3) : 5 + random.nextInt(3)) : groups(before) + "::" + groups(after);
        if (!end.isEmpty()) text += (text.endsWith(":") || one(30) ? "" : ":") + end;
        return text + (one(4) ? "%" + some(4, "a", "Z", "0", "_", ".", "25") : "");
    }
    static String authority() {
        String user = one(3) ? word(4) + (one(3) ? ":" + word(3) : "") + "@" : "";
        String host = switch (random.nextInt(8)) {
            case 0 -> ipv4();
            case 1, 2, 3, 4 -> "[" + ipv6() + "]";
            case 5 -> word(5);
            case 6 -> "";
            default -> some(5, "a", "b1", "-", ".", "com", "1");
        };
        return user + host + (one(3) ? ":" + (one(3) ? word(2) : number()) : "");
    }
    static String link() {
        String text = one(2) ? some(4, "a", "B", "1", "+", "-", ".") + ":" : "";
        if (one(5)) return text + word(4) + (one(2) ? some(4, "[", "]", "/", "?", ":", "@") : "") + (one(3) ? "#" + word(3) : "");
        if (!one(4)) text += "//" + authority();
        if (!one(3)) text += some(5, "/", "a", ":", "@", "%20", ".", "\u00e9", "b");
        if (one(3)) text += "?" + some(4, "?", "/", "[", "]", "a", "=", "&", "%41", "\u00e9");
        if (one(3)) text += "#" + some(4, "?", "/", "[", "]", "a", "=", "&", "%41", "\u00e9");
        return text;
    }
    /** Takes something out, puts something in, or doubles something. By code points, as a text of Rust has no half ones. */
    static String mutate(String text) {
        for (int i = random.nextInt(3); i >= 0; i--) {
            int[] points = text.codePoints().toArray();
            int from = random.nextInt(points.length + 1), to = Math.min(points.length, from + random.nextInt(3));
            String middle = new String(points, from, to - from);
            text = new String(points, 0, from) + switch (random.nextInt(4)) {
                case 0 -> "";
                case 1 -> any(PARTS);
                case 2 -> middle + middle;
                default -> any(PARTS) + middle;
            } + new String(points, to, points.length - to);
        }
        return text;
    }

    static boolean accepts(String text) {
        try {
            new URI(text);
            return true;
        } catch (URISyntaxException e) {
            return false;
        }
    }

    static void write(Writer out, String text) throws IOException {
        StringBuilder line = new StringBuilder(accepts(text) ? "+\"" : "-\"");
        for (char it : text.toCharArray()) {
            if (it < ' ' || it > '~') line.append(String.format("\\u%04x", (int) it));
            else if (it == '"' || it == '\\') line.append('\\').append(it);
            else line.append(it);
        }
        out.write(line.append("\"\n").toString());
    }

    public static void main(String[] args) throws IOException {
        int count = Integer.parseInt(args[1]);
        random = new Random(Long.getLong("seed", 0));
        try (Writer out = Files.newBufferedWriter(Path.of(args[0]), StandardCharsets.US_ASCII)) {
            for (String text : CHOSEN) write(out, text);
            if (count == 0) return;
            // Every character there is, except for halves of surrogate pairs
            for (int point = 0; point <= Character.MAX_CODE_POINT; point++) {
                if (point < Character.MIN_SURROGATE || point > Character.MAX_SURROGATE) write(out, "a" + Character.toString(point));
            }
            for (int i = 0; i < count; i++) {
                write(out, switch (i % 5) {
                    case 0, 1 -> link();
                    case 2 -> mutate(link());
                    case 3 -> mutate(any(CHOSEN));
                    default -> some(8, PARTS);
                });
            }
        }
    }
}
