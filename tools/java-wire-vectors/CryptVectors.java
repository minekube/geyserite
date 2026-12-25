import java.io.PrintStream;
import java.lang.reflect.Constructor;
import java.math.BigInteger;
import java.security.*;
import java.security.interfaces.XECPrivateKey;
import java.security.spec.*;
import java.util.*;
import javax.crypto.SecretKey;
import org.geysermc.mcprotocollib.network.crypt.*;

/**
 * Runs the key exchange of the login with the classes of MCProtocolLib. The private keys are made up
 * from fixed seeds, nothing is captured.
 *
 * Usage, like Vectors.java:
 *   java -cp out:LIB CryptVectors > crates/geyserite-protocol-java/tests/data/java_crypt_26.4.1.txt
 */
public class CryptVectors {
    static KeyPair pair(int seed) throws Exception {
        // A generator that gives the same bytes in every run
        SecureRandom random = new SecureRandom() {
            final Random fixed = new Random(seed);
            @Override public void nextBytes(byte[] bytes) { fixed.nextBytes(bytes); }
        };
        return SessionKeyExchange.createKeyPair(random);
    }
    static String hex(byte[] bytes) { return HexFormat.of().formatHex(bytes); }
    static byte[] raw(PublicKey key) { byte[] all = key.getEncoded(); return Arrays.copyOfRange(all, 12, all.length); }

    public static void main(String[] args) throws Exception {
        long[] salts = {0, 1, -1, Long.MIN_VALUE, 0x0123456789ABCDEFL, -7046029254386353131L};
        String[][] names = {{"", "Steve"}, {"server", "Al\u00e4x"}, {"12345678901234567890", "_"}};
        int index = 0;
        for (long salt : salts) for (boolean auth : new boolean[]{false, true}) {
            String[] name = names[index % names.length];
            int version = index % 2 == 0 ? 779 : -5;
            KeyPair server = pair(index * 2 + 1), client = pair(index * 2 + 2);
            SessionCommonInfo info = new SessionCommonInfo(version, salt, auth);
            SessionKeys keys = new SessionKeyExchange(info, name[1], false, client).createSessionKeys(new PublicPeerInfo(server.getPublic(), name[0]));
            SessionKeys other = new SessionKeyExchange(info, name[0], true, server).createSessionKeys(new PublicPeerInfo(client.getPublic(), name[1]));
            byte[] signature = keys.computeIntegrityDigest();
            if (!Arrays.equals(signature, other.computeIntegrityDigest())) throw new IllegalStateException();
            IVPair iv = new IVPair(signature);
            AESEncryption aes = new AESEncryption(keys.streamAToB(), keys.streamBToA(), iv.serverToClient(), iv.clientToServer());
            byte[] plain = "The quick brown fox jumps over 1".getBytes();
            byte[] sent = new byte[plain.length], received = new byte[plain.length];
            aes.encrypt(plain, 0, plain.length, sent, 0);
            aes.decrypt(plain, 0, plain.length, received, 0);
            System.out.println(String.join(" ",
                "-" + name[0], name[1], "" + version, "" + salt, "" + auth,
                hex(((XECPrivateKey) client.getPrivate()).getScalar().get()),
                hex(raw(server.getPublic())), hex(raw(client.getPublic())),
                hex(signature), keys.computeKeysAuthenticationDigest(),
                hex(iv.serverToClient().getIV()), hex(iv.clientToServer().getIV()),
                hex(keys.streamAToB().getEncoded()), hex(keys.streamBToA().getEncoded()),
                hex(sent), hex(received)));
            index++;
        }
    }
}
