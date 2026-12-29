<!-- Written by docs/readme/build.ts, don't change it by hand -->
# Geyserite, geyserlite and Geyser in numbers

All numbers behind the short table in the [README](../README.md). What is compared, what each number means, what they don't tell and how to repeat them is in [README.md](README.md) here.

## In numbers

| Smallest container for | Geyserite | geyserlite | geyserlite, tuned | Geyser | Geyser, tuned |
| --- | ---: | ---: | ---: | ---: | ---: |
| 20 players | **32&nbsp;MB** | not with 2,048&nbsp;MB | **896&nbsp;MB** | **1,280&nbsp;MB** | **768&nbsp;MB** |
| 100 players | **40&nbsp;MB** | not with 2,048&nbsp;MB | not with 2,048&nbsp;MB | **2,048&nbsp;MB** | **1,536&nbsp;MB** |

Simulated players with 40 mobs around each of them, over RakNet, with 4 processors
of this machine: Hetzner CCX43, 16 dedicated vCPUs (AMD EPYC-Milan), a shared host. Measured on 2026-12-28. A container is large enough if everybody stays while they walk for 45 seconds, and a round trip takes at most twice as long as with 2,048 MB, plus 20 ms. The documented command of Geyser asks for a heap of 1024 MiB (`-Xms1024M`), and its limit is mostly that. The tuned one shows what Geyser needs. geyserlite as it is released has a heap of at most 256 MiB, whatever its container has, and the tuned one takes a share of the memory. Its newest release speaks an older version of Java, so ViaProxy translates for it. What ViaProxy needs is not in its numbers, only the time is. [All results](results/2026-12-28-linux-x86_64.json)

With 20 players, geyserlite kept all of them in 0 of 3 runs. With 100 players, geyserlite kept all of them in 0 of 3 runs. With 100 players, geyserlite, tuned kept all of them in 0 of 3 runs. With 100 players, Geyser had to wait for a processor in up to 54 % of the time, so its round trips are partly waiting. With 100 players, Geyser, tuned had to wait for a processor in up to 54 % of the time, so its round trips are partly waiting.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../docs/images/numbers-dark.svg">
    <img src="../docs/images/numbers-light.svg" alt="The proxies in numbers, see the table below" width="640">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../docs/images/memory-dark.svg">
    <img src="../docs/images/memory-light.svg" alt="Memory of the proxies with up to 100 players, see the table below" width="640">
  </picture>
</p>

Less is better everywhere. Unless it says something else, each may use 2,048 MB. Java takes the heap that it is allowed to have, so the smallest container says more about what is needed. A round trip goes twice through the proxy, without a network and with `forward-player-ping`, which is off by default.

## All numbers, and how they were measured

|  | Geyserite | geyserlite | geyserlite, tuned | Geyser | Geyser, tuned |
| --- | ---: | ---: | ---: | ---: | ---: |
| Smallest container for 20 players | 32 MB | 2,048 MB are not enough | 896 MB with `-XX:MaximumHeapSizePercent=35` | 1,280 MB | 768 MB with `-XX:MaxRAMPercentage=35` |
| Smallest container for 100 players | 40 MB | 2,048 MB are not enough | 2,048 MB are not enough | 2,048 MB | 1,536 MB with `-XX:MaxRAMPercentage=65` |
| Memory before anybody plays | 38 MB (38 to 39 MB) | not measured | 384 MB (357 to 399 MB) | 1,016 MB (1,011 to 1,031 MB) | 663 MB (663 to 686 MB) |
| Memory with 20 players | 53 MB | lost players | 789 MB (783 to 963 MB) | 1,592 MB (1,560 to 1,599 MB) | 1,128 MB (1,108 to 1,178 MB) |
| Memory with 100 players | 81 MB (81 to 82 MB) | lost players | lost players | 1,641 MB (1,631 to 1,661 MB) | 1,696 MB (1,689 to 1,699 MB) |
| Processor time per player and second, 20 players | 21 ms (21 to 22 ms) | lost players | 67 ms (66 to 68 ms) | 42 ms (41 to 45 ms) | 43 ms (42 to 45 ms) |
| Processor time per player and second, 100 players | 15 ms | lost players | lost players | 36 ms | 36 ms (36 to 37 ms) |
| Round trip through the proxy, 20 players | 18 ms (17 to 18 ms) | lost players | 14 ms (13 to 14 ms) | 13 ms (13 to 14 ms) | 13 ms (13 to 15 ms) |
| Round trip through the proxy, 100 players | 20 ms (19 to 20 ms) | lost players | lost players | 17 ms (16 to 19 ms) | 17 ms (16 to 18 ms) |
| The slowest 1 % of the round trips, 20 players | 24 ms (24 to 29 ms) | lost players | 57 ms (57 to 228 ms) | 35 ms (35 to 47 ms) | 42 ms (36 to 43 ms) |
| The slowest 1 % of the round trips, 100 players | 36 ms (30 to 36 ms) | lost players | lost players | 213 ms (199 to 281 ms) | 213 ms (200 to 213 ms) |
| From a restart until it answers a ping | 305 ms (251 to 319 ms) | 4.1 s (4 to 4.3 s) | 4 s (4 to 4.2 s) | 4.5 s (4.4 to 4.5 s) | 3 s (2.9 to 3 s) |
| From a restart until the first player is in the world | 993 ms (889 ms to 1 s) | 5.1 s (5 to 5.7 s) | 5.2 s (5.1 to 5.3 s) | 5.8 s (5.5 to 5.8 s) | 4 s (3.8 to 4 s) |
| Size of the program, without a JRE | 36 MB | 182 MB | 182 MB | 64 MB | 64 MB |

The median of at least three runs, with the lowest and the highest. Memory, processor time and round trips are
from 30 seconds in which everybody walks around. The first players had walked for 5.3 minutes before, as Java gets faster while it runs. The machine has 16 cores, 61 GB and linux 6.8.0-155-generic. The start is one with the files of an earlier run.

- Geyserite: geyserite 0.1.0, `geyserite`
- geyserlite: 0.7.15, Geyser 2.12.2-b1351 (58c6313e8), `/geyserlite --nogui -DGeyser.RakRateLimitingDisabled=true`
- geyserlite, tuned: 0.7.15, Geyser 2.12.2-b1351 (58c6313e8), `/geyserlite --nogui -Xmx0 -XX:MaximumHeapSizePercent=50 -DGeyser.RakRateLimitingDisabled=true`
- Geyser: 2.13.0-b1358, jdk-25.0.5.1+2, `java -Xms1024M -DGeyser.RakRateLimitingDisabled=true -jar /opt/geyser.jar --nogui`
- Geyser, tuned: 2.13.0-b1358, jdk-25.0.5.1+2, `java -XX:+UseG1GC -XX:+UseCompactObjectHeaders -XX:MaxRAMPercentage=50 -XX:AOTCache=/opt/geyser.aot -DGeyser.RakRateLimitingDisabled=true -jar /opt/geyser.jar --nogui`
- geyserlite lost players in 6 of 6 runs, which are not in the numbers. `problem` in `runs` says what happened.
- geyserlite, tuned lost players in 3 of 6 runs, which are not in the numbers. `problem` in `runs` says what happened.
- The Java images are our own: Geyser is only a jar, and they have it on eclipse-temurin:25-jre. Compare `program`, not the images.
- With the documented command, Geyser has a heap of 1024 MiB whatever the limit is (-Xms1024M). So its smallest limit says more about this flag than about what Geyser needs, which `java-tuned` shows.
- geyserlite is Geyser 2.12.2-b1351, which only speaks Java 26.3, and the servers here speak 26.4.1. So ViaProxy 3.5.1 translates between them, in a container of its own. Its memory and processor time don't count for geyserlite, but its time is in the round trips, the joins and the first player.
- As released, geyserlite has at most 256 MiB for its heap, whatever the limit is. `geyserlite-tuned` has a share of the limit instead.
- The search for the smallest limits started with those of 2026-12-28-linux-x86_64-limits.json, which was a search over all sizes of the heap. Here only the best size of it was tried and those next to it.

**With more load, 3 runs:** The same as above, but every mob moves in each tick, about three times as often as on a real server. Geyser was only measured with the tuned command here. [All results](results/2026-12-28-linux-x86_64-heavy.json)

Simulated players with 40 mobs around each of them, over RakNet, with 4 processors
of this machine: Hetzner CCX43, 16 dedicated vCPUs (AMD EPYC-Milan), a shared host. Measured on 2026-12-28. geyserlite as it is released has a heap of at most 256 MiB, whatever its container has, and the tuned one takes a share of the memory. Its newest release speaks an older version of Java, so ViaProxy translates for it. What ViaProxy needs is not in its numbers, only the time is.

With 100 players, geyserlite kept all of them in 0 of 3 runs. With 100 players, geyserlite, tuned kept all of them in 0 of 3 runs. With 100 players, Geyser, tuned had to wait for a processor in up to 84 % of the time, so its round trips are partly waiting.

|  | Geyserite | geyserlite | geyserlite, tuned | Geyser, tuned |
| --- | ---: | ---: | ---: | ---: |
| Memory before anybody plays | 38 MB (38 to 39 MB) | not measured | not measured | 684 MB (652 to 700 MB) |
| Memory with 100 players | 82 MB (81 to 83 MB) | lost players | lost players | 1,666 MB (1,648 to 1,671 MB) |
| Processor time per player and second, 100 players | 16 ms (15 to 16 ms) | lost players | lost players | 38 ms (38 to 39 ms) |
| Round trip through the proxy, 100 players | 13 ms (12 to 20 ms) | lost players | lost players | 698 ms (606 to 705 ms) |
| The slowest 1 % of the round trips, 100 players | 39 ms (35 to 47 ms) | lost players | lost players | 5.9 s (5.7 to 6.7 s) |

## What players can do

The [scenes](../e2e/README.md#whole-sessions-on-a-real-server) in which simulated players join a real Paper server, build, trade, ride and die. They were written for Geyserite, so that it passes says only that it does what we test. For every failure of the others we read their source, and it only counts if players can notice it. 2026-12-28, [all results](results/2026-12-28-linux-x86_64-scenes.json)

|  | Geyserite | geyserlite | Geyser |
| --- | ---: | ---: | ---: |
| Player scenes passed | 116 of 116 | 95 of 105 | 108 of 112 |
| Not counted, see below | 0 | 11 | 4 |

<details>
<summary>What geyserlite did not pass</summary>

- `configuration::code_of_conduct`, `talk::dialogs`, `forms::statistics`, `forms::advancements`, `forms::settings`, `forms::gamerules`, `forms::floodgate`: Forms arrive without their buttons, texts and inputs, as the program lacks what Java needs to read and write them (reflection of GraalVM).
- `blocks::block_entities`: The window of a jigsaw block shows no pool, whatever it is on the server.
- `texts::book`: When a player fills a page of a book to its limit of 256 characters and signs it, the last two are not shown anymore.
- `entities::first_painting`: The painting Alban is missing. It is the default of Java, so Paper doesn't name it, and Geyser waits for the name.

Not counted, as the scene or the version of Java is the reason, and not geyserlite:

- `versions::play_with_each`: It does not know the bricks of snow of Java 26.4, and ViaProxy shows another block instead.
- `blocks::every_block`, `blocks::every_block_alone`: The new blocks of Java 26.4 look like older ones that ViaProxy chose.
- `catalog::every_item`: The server corrects new items of Java 26.4 after a move, as ViaProxy made older ones of them.
- `catalog::creative_menu`: The creative menu shows the new items of Java 26.4, but nobody can take them, as this version does not know them.
- `texts::long_pages`: Of a page with 300 characters the client gets 254, where the scene wants the 256 that fit. Nobody can read the rest either way.
- `items::lodestone_compass`: The scene asks where a compass without a lodestone points to, and gets no answer. Nobody has checked if the real game ever asks that.
- `adventures::end_portal`: blocks::every_block had left its blocks where this scene lets the player come home. Without them, it passes.
- `looks::every_entity`: The new mobs and projectiles of Java 26.4 look like older ones that ViaProxy chose.
- `events::every_event`: ViaProxy translates the explosion of a creeper in Java 26.4 with a few more effects.
- `items::craft_without_a_table`: The scene puts four items into the crafting grid with one request, and the answer lacks the last. Nobody has checked if the real game ever does it with one.

</details>

<details>
<summary>What Geyser did not pass</summary>

- `blocks::block_entities`: The window of a jigsaw block shows no pool, whatever it is on the server.
- `catalog::creative_menu`: Whoever takes a hopper minecart from the creative menu gets one with a furnace.
- `texts::book`: When a player fills a page of a book to its limit of 256 characters and signs it, the last two are not shown anymore.
- `entities::first_painting`: The painting Alban is missing. It is the default of Java, so Paper doesn't name it, and Geyser waits for the name.

Not counted, as the scene or the version of Java is the reason, and not Geyser:

- `texts::long_pages`: Of a page with 300 characters the client gets 254, where the scene wants the 256 that fit. Nobody can read the rest either way.
- `items::lodestone_compass`: The scene asks where a compass without a lodestone points to, and gets no answer. Nobody has checked if the real game ever asks that.
- `events::every_event`: It notes an error for explosions without a sound of their own, which a player does not notice.
- `items::craft_without_a_table`: The scene puts four items into the crafting grid with one request, and the answer lacks the last. Nobody has checked if the real game ever does it with one.

</details>
