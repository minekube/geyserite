# The plugins

Java wrappers that start Geyserite next to a server. [docs/plugins.md](../docs/plugins.md) says what they do for the owner of a server.

| Folder | What is in it |
| --- | --- |
| `common` | Everything: finds the program, starts it, watches it, takes over the config of Geyser, runs the command. Java 17, no libraries |
| `paper`, `velocity`, `fabric` | What each server calls differently: where it listens, its folders, its log, its commands |

```bash
./gradlew test                                         # with a program that only pretends
GEYSERITE_BIN=<geyserite> ./gradlew test               # also with the real one
./gradlew dist -Pprograms=<directory>                  # the three jars, in build/dist
../tools/plugins.sh                                    # all of it, with players on real servers
```

You need Java 25. The directory has the programs with the names they have in a release, such as `geyserite-linux-amd64`. The jars only start files with the
checksums of these. Without the option they start none, unless `program` is set. The version comes from `Cargo.toml` in the root.

## Rules

- **Keep it thin.** What Geyserite can do itself belongs there. The plugin only knows what a program can't: the server that it runs next to.
- **Never stop or slow the server.** All that takes time is on a thread of its own, and whatever goes wrong ends as one clear message in the log.
- **No libraries**, and nothing that is only in the newest version of a server. The versions in the `build.gradle.kts` files are the oldest
  servers that it runs on. Fabric is the exception: its game changes too much.
- **Decide like the plugin of Geyser** where both have the same choice, such as the port or Floodgate, so that nobody has to learn it again.
  `GeyserImpl.startInstance` and `bootstrap/` in `upstream/GeyserMC/Geyser` show how.
