# Started by another program

A program can start and stop Geyserite itself, such as a proxy in front of the Java servers. If it already starts Geyser that way, as
the jar or as a native image, Geyserite can take that place with the same config, key and arguments.

```bash
geyserite --nogui -DgeyserSignalingAddress=0.0.0.0 -Xmx512m   # in a folder with config.yml and the key of Floodgate
```

- **Arguments:** system properties of Geyser set the same as there. Those for the JVM, such as `-Xmx512m` or `-Dio.netty...`, do nothing,
  and the log lists them, system properties without their values. `geyserite --help` shows the arguments of Geyserite.
- **Addresses:** UDP listens on the `address` of the config. `-DgeyserSignalingAddress`, or the environment variable
  `GEYSER_SIGNALING_ADDRESS`, is the IP address for signaling, for hosts where TCP does not arrive at the address that UDP needs.
- **Start:** players can join after the line on stdout that has `Done (` in it. With another `default-locale`, that line is translated. The
  file `cache/health` is there before it in any language, and `geyserite --health` asks whether players can still join.
- **Players:** with `use-haproxy-protocol` under `advanced.java`, the address of each player comes with the PROXY protocol, version 2. With
  `auth-type: floodgate` the host name has who they are. A proxy that terminates Floodgate decrypts that with the same key, and
  the Java servers behind it need neither. Geyserite only uses stdin, stdout and stderr of what it inherits. A program that waits for
  reports about players on another file, from a Geyser with changes for that, gets none.
- **End:** SIGTERM sends the players away and ends with 0. A start that fails, or a listener that is lost, ends with 1, and wrong
  arguments with 2. It never ends with 0 unasked, so any other code is a reason to start it again.
- **With its parent:** `--stop-with-input` stops it the same way when its stdin ends. The system closes that pipe when the program that
  started it is gone, also after a crash or `kill -9`, so nothing keeps the port. It also stops it where there is no SIGTERM, on Windows.
  Commands still work until then. Keep the pipe open, as `/dev/null` ends at once.
- **Version:** `geyserite --help` prints `git.commit.id` and `git.build.version` of the Geyser it is a port of. Both are also in the file of the
  program as plain text.
