# Extensions

**Extensions that were written for Geyser don't run.** They are `.jar` files and need Java, which Geyserite doesn't have. If there are some
in the folder `extensions`, players can still join, and the log has a warning for each of them:

```
Cannot load extension Hub v1.2, as it is written for Java. Geyserite only runs extensions written for it.
```

If your server depends on one, stay with Geyser until there is another way.

## What works instead

Much of what extensions are used for needs none:

| You want | Use |
| --- | --- |
| Custom items, blocks, skulls, biomes and waypoint styles | The [mapping files](https://geysermc.org/wiki/geyser/custom-items/) of Geyser, in `custom_mappings`. See the [known problem](running.md#known-problems) with biomes |
| Textures, models and sounds | Resource packs of Bedrock, in `packs` |
| Forms for Bedrock players | A plugin on the Java server that uses the API of [Floodgate](https://geysermc.org/wiki/floodgate/), as with Geyser |
| Any item in the off hand, as with EmoteOffhand, or other actions on a button, as with GeyserExtras | The [extras](extras.md#actions) of Geyserite. `/geyser offhand` swaps the hands without them |
| Capes and ears from other websites, as with ThirdPartyCosmetics | The [extras](extras.md#capes-and-ears) of Geyserite |
| Worlds taller than what Bedrock shows, as with Hauteur | The [extras](extras.md#tall-worlds) of Geyserite |
| Anything about the game itself | A plugin on the Java server. It doesn't notice which of the two is in front of it |

Only an extension can add custom entities, commands to Geyserite itself, or move the camera of a player, for example.

## Writing one in Rust

An extension is compiled into the program, so it means building your own Geyserite. There is nothing to download and put into a folder.

[`test_extension`](../crates/geyserite-standalone/examples/test_extension) shows most of it: forms, skins, emotes, the camera, fog, commands and
events. Start it with a config of its own, join, and type `/exttest help`:

```bash
cargo run --release -p geyserite-standalone --example test_extension -- path/to/config.yml
```

1. Implement `Extension` of `geyserite_core::extension`. In `enable` it subscribes to events, which have the names and the meaning they have in
   the [API of Geyser](https://geysermc.org/wiki/geyser/events/). Nearly all are in [`geyserite-api`](../crates/geyserite-api/src/event), the one for commands in `geyserite_core::event`.
2. Register it before the start: `geyser.extension_manager().register(Arc::new(YourExtension::default()))`. The example does that in a small
   program without a console. To keep the console, add the line to [`main.rs`](../crates/geyserite-standalone/src/main.rs) of Geyserite,
   right after `Geyser::load`.

The API is not published on crates.io, and it can change with every version.
