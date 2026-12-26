# What went wrong while porting, and the rule that came out of it

Each rule has the reason and one case that really happened in this repository.

## Read the right source

- **Read the whole target file, not the diff.** What a method needs is often in another part of the class, a superclass or
  an annotation. Example: entity metadata that a superclass sets first. A warden got a heartbeat of 40 at its spawn, Java
  sends 0.
- **Take the revision that Geyser declares.** `bun run sync:status` in `tools/port-analyzer` names the commit of each
  dependency. A checkout that is just lying around is not that revision: reviewers compared with such folders and reported
  gaps that don't exist.
- **Check that the submodule is there.** In an empty submodule folder, `git show` silently answers for the repository around it.
  `git -C upstream/<owner>/<name> rev-parse --show-prefix` has to print an empty line.
- **Known bugs of Java stay, unless somebody decides otherwise.** Clients of 26.45 leave a server with custom biomes. The Java
  Geyser has the same, so we do it as well and say so. A difference on purpose has its reason in a comment and in
  `known.tsv` or `known.rs`.

## Don't guess what a table or a property says

- **No rules made from names.** Oak trapdoors always played the closing sound, because the code asked for names that end
  with `_trapdoor`, and in Bedrock this one is `minecraft:trapdoor`. Sea lanterns and dead corals broke under a piston
  because of `_lantern` and `_coral`. Read the property of the block state, or the table that Java reads.
- **No constants from a recording.** The entity properties at the login came from an old recording and were sent on top of the
  calculated ones: 23 packets instead of 13. A recording shows what happened once, the source says why.
- **Test inputs come from Java, too.** The tests of custom items used the key `name`. Java reads `bedrock_identifier`, so all
  tests passed and no real file loaded. Take the files and tests of upstream, or real files of users.
- **Numbers have a width and a rounding.** Java turns angles in a table of sines, wraps degrees as `float`, and lets an angle
  over 180 degrees go around in a byte. Ours used the exact sine and `double`, and cut the angle off.

## Order is behavior

- **Packets and fields:** keep the order, and the number of packets. A bee gets its property and its flag in two packets.
- **Lists that Java takes out of a file** have the order of the file, such as the data-driven blocks.
- **Hash maps of Java:** if the client or the choice of a value depends on the order, port the order. An item that belongs to two
  archetypes of the sulfur cube gets the first one in Java's map. If nothing depends on it, sort, and list the difference as known.
- **Hash maps of Rust** have another order in each run. Never write one to the wire. The NBT of an item was, so the same
  written book was unequal to itself and opened a second time as a lectern.

## A class is ported when players get there

- **Connect it.** `/geyser ping` always said 0: the function that sets it was ported, and nobody called it. Look for the callers in Java
  and check each of them in Rust.
- **Every state of the connection counts.** Java finds a translator by the packet alone, so it also runs before the game starts.
  Here each state has its own handler, and the commands of a server were ignored in the configuration.
- **Update what is generated,** see step 3 of the skill. `table_fits` compares the file with what the writer makes, so it
  can't see a mistake that the reader makes. Test the function that the program calls as well.

## Rust traps that cost hours

- **A guard in the arguments of a call lives until the call is over.** In
  `session.disconnect(&reason(session.upstream().read().disconnect_reason()))` the read lock was held while the session ended.
  The end reads the same lock again. As soon as somebody waits to write in between, `parking_lot` lets no new reader in, and both
  wait forever. That player was "already logged in" until a restart, and nearly all live scenarios failed. Clippy doesn't see it.
  Take the value out first:

  ```rust
  let reason = session.upstream().read().disconnect_reason();
  session.disconnect(&end_message(reason));
  ```

  The same holds for the head of a `match`, `if let` and `for`.
- **Hold no lock while foreign code runs:** handlers of extensions, `Drop` of a value that somebody else made, and lookups that
  wait for an answer. Handlers were dropped under the lock of the event bus, and one that unsubscribes in its `Drop` would have
  waited for itself. Take them out under the lock, drop them after it.
- **Limits count bytes, not entries.** A queue had room for 4,096 packets. With 8 KB each that is 32 MB for one player. Count
  what an entry needs in memory, not on the wire: 1 byte in a packet became 112 bytes, 8 MiB of a chat type 369 MB.
- **A limit needs a lower end.** "Above the limit, the client with the most has to leave" ended 10 of 10 honest logins, as
  90 small connections filled the limit and a login then was the largest. Say who may never be hit, and simulate it.
- **Work has to have a limit as well as memory.** 4,000 recipes, 100 kB together, became 6 million recipes for the client. Repeated
  entries, tags with everything in them and lists that are searched for each entry are the usual ways.
- **Only this session's tasks may wait.** Reading a file, unpacking an image or a slow disk belongs into a blocking task. A
  large resource pack once held up all other players.

## Before you say it is done

`bun run parity <Class>` compares texts, numbers, constants, packets, calls and conditions. It finds about a third of the mistakes
that somebody puts in, and about four of five with `--since`. So no finding is no proof. What the other tests prove is in
[what a test proves](../../geyser-equivalence-testing/references/what-a-test-proves.md).
