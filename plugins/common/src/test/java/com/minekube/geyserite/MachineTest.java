package com.minekube.geyserite;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.DisabledOnOs;
import org.junit.jupiter.api.condition.OS;
import org.junit.jupiter.api.io.TempDir;

class MachineTest {
    @TempDir
    Path folder;

    /** Where the file says that a process has this library in memory */
    private Path maps(String name, String content) throws Exception {
        Path library = Files.writeString(folder.resolve(name), content);
        return Files.writeString(folder.resolve("maps"), """
                55d0c0a00000-55d0c0a01000 r--p 00000000 08:01 131 /usr/bin/java
                7f1c40000000-7f1c40021000 rw-p 00000000 00:00 0
                7f1c4a000000-7f1c4a028000 r--p 00000000 08:01 1234                       %s
                """.formatted(library));
    }

    @Test
    void knowsTheReleasedPrograms() throws Problem {
        Path none = folder.resolve("none");
        assertEquals("linux-amd64-musl", Machine.target("Linux", "amd64", none));
        assertEquals("linux-arm64-musl", Machine.target("Linux", "aarch64", none));
        assertEquals("windows-amd64", Machine.target("Windows Server 2025", "amd64", none));
        assertEquals("darwin-arm64", Machine.target("Mac OS X", "aarch64", none));
    }

    @Test
    void refusesOtherMachines() {
        for (String[] machine : new String[][] {
            {"Linux", "x86"}, {"Linux", "riscv64"}, {"Windows 11", "aarch64"}, {"Mac OS X", "x86_64"}, {"FreeBSD", "amd64"}
        }) {
            Problem problem = assertThrows(Problem.class, () -> Machine.target(machine[0], machine[1], folder));
            assertTrue(problem.getMessage().contains(machine[0] + " on " + machine[1]), problem.getMessage());
        }
    }

    // The files have a drive in front there
    @Test
    @DisabledOnOs(OS.WINDOWS)
    void takesTheStaticProgramUnlessTheLibraryIsNewEnough() throws Exception {
        String text = "x".repeat((1 << 16) - 5);
        assertEquals("linux-amd64", Machine.target("Linux", "amd64", maps("libc.so.6", text + "GLIBC_2.36\0")));
        assertEquals("linux-amd64-musl", Machine.target("Linux", "amd64", maps("libc-2.31.so", "GLIBC_2.31\0")));
        assertEquals("linux-amd64-musl", Machine.target("Linux", "amd64", maps("libc.so.6", "GLIBC_2.3\0")));
        assertEquals("linux-amd64-musl", Machine.target("Linux", "amd64", maps("ld-musl-x86_64.so.1", "GLIBC_2.36\0")));
    }
}
