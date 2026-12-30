# Extras

Geyser has extensions for some things that many servers want. They are written in Java, so [they don't run here](extensions.md). The most
popular ones are built into Geyserite instead. **All of them are off until you turn them
on**, and then nothing is different from Geyser.

They are in the section `extras` of `config.yml`. If your file is older and doesn't have it, add it yourself. A change counts after a
restart.

| Extra | What it does | Option |
| --- | --- | --- |
| [Actions](#actions) | An emote or another button swaps the hands, opens a menu and more | `actions` |
| [Menu](#menu) | `/geyser menu` with the off hand, statistics, the player list and more | `menu` |
| [Capes and ears](#capes-and-ears) | Bedrock players see capes from OptiFine, MinecraftCapes and LabyMod | `cosmetics` |
| [No jitter far away](#no-jitter-far-away) | Bedrock players 100,000 blocks away from 0/0 see the same smooth world as at the spawn | `fix-distance-jitter` |
| [Tall worlds](#tall-worlds) | Bedrock players see, build and move at every height of a world, for example at y = 1950 | `show-tall-worlds` |

## Actions

Java Edition has keys that phones and controllers don't have, for example the one for the off hand. With this a button that Bedrock players
do have can do it:

```yaml
extras:
  actions:
    emote: swap-offhand
```

These buttons can do something else:

| Option | When | Good to know |
| --- | --- | --- |
| `emote` | The player picks any emote | Works on every device. Others still see the emote, unless it is `disabled` |
| `double-inventory` | They open the inventory twice quickly | A single press opens it a fifth of a second later, as Geyserite has to wait for the second one |
| `sneak-inventory` | They open the inventory while sneaking | |
| `pick-block` | They pick a block or an entity | Most phones have no button for it. It does nothing if the player looks into the air |
| `sneak-drop` | They drop an item from the hotbar while sneaking | The item stays |

And this is what they can do:

| Action | What happens |
| --- | --- |
| `default` | What the button always does |
| `disabled` | Nothing |
| `swap-offhand` | The items of both hands change places |
| `open-inventory` | The inventory opens |
| `menu` | The [menu](#menu) opens. This needs `menu: true` |
| `player-list` | The player list of Java Edition opens |
| `advancements` | The advancements open |
| `statistics` | The statistics open |
| `toggle-tooltips` | Advanced tooltips go on or off, as with F3 + H in Java Edition |
| `reconnect` | The player leaves and joins again |

`reconnect` does nothing for players who joined through a friend or found the server in their own network, as there is no address to come back to.

## Menu

A form with everything that is hard to reach on Bedrock:

```yaml
extras:
  menu: true
```

Players open it with `/geyser menu`, or with a button that has the action `menu`:

```yaml
extras:
  menu: true
  actions:
    double-inventory: menu
```

It has the off hand, a reconnect, the settings of Geyser, advancements, statistics, the player list, and the links of the server if there are any.

The player list shows what players on Java Edition see with Tab: the names as the server writes them, the texts above and below, and the
pings. It has up to 80 players, as in Java Edition. A click on a Bedrock player opens their profile.

The command has the permission `geyser.command.menu`, which everybody has by default. Without the menu there is no such command.

## Capes and ears

Many players on Java Edition have a cape or ears from another website than Mojang's. With this, Bedrock players see them too:

```yaml
extras:
  cosmetics:
    capes: true
    ears: true
```

**This tells other websites who plays on your server.** Geyserite asks OptiFine with the name of each Java player, and MinecraftCapes and
LabyMod with the UUID. Bedrock players are looked up as well if they play with a Java account: those who linked one, and everybody with
`auth-type: online`. About other Bedrock players nothing is sent. Say so in the privacy policy of your server, if you have one.

Geyserite asks one website after another, and the first cape counts. It comes before the cape from Mojang. You can change the order, remove
some, or add your own:

```yaml
extras:
  cosmetics:
    capes: true
    cape-urls:
      - https://optifine.net/capes/{username}.png
      - https://capes.example.com/{uuid}.png
```

`{username}` is the name of the player, `{uuid}` the UUID without dashes and `{full_uuid}` the one with them. The answer has to be a PNG.

- Nobody waits for these websites. A player shows up with the normal skin, and the cape follows as soon as it is there.
- A website has 3 seconds to answer, then the next one is asked. The answer counts for an hour, so a new cape can take that long. A website
  that is down or busy is asked again after a minute.
- Only players with a Java account are looked up. A server in offline mode only knows them if a proxy in front of it checks the accounts.
- Capes don't move, and large ones are scaled down to 64x32 pixels, as Bedrock needs that. Answers above 1 MB or 2048x1024 pixels are left out.
- An address of yours can be in your own network. A redirect only counts if it leads to a public address, and not from https to http.

## No jitter far away

Far away from 0/0, blocks, entities and the own movement shake on Bedrock, from some 10,000 blocks on and worse with every step
([MCPE-101723](https://bugs.mojang.com/browse/MCPE-101723)). The client calculates positions with 32 bits, Java Edition has 64. With this it
doesn't happen:

```yaml
extras:
  fix-distance-jitter: true
```

The client then always thinks that it is near 0/0. Geyserite subtracts whole chunks from every position that it sends, and adds them to every
position that it gets. The Java server and its plugins don't notice.

**Players who join, teleport or change the world within 8,192 blocks of 0/0 have everything as without the option.** Farther out, they get a
0/0 of their own. If they get more than 16,384 blocks away from it, it moves to them, and the client loads the chunks around them again. The
nearest ones come at once, the others within about a second. Nobody falls or leaves their vehicle. While a chest or another window is open,
or the player is in bed, it waits. It also moves only when it has to, so players who walk home from far away can still have their own 0/0
there.

What players notice:

- **The coordinates are in another place.** The client can only show where it thinks it is. While that is wrong, its display is hidden, and
  the right coordinates are in the action bar above the hotbar, as `x, y, z`. A text of the server there comes first, and the coordinates are
  back three seconds after it. They follow the same rules as always: `gameplay.show-coordinates`, the setting of the player and
  `reducedDebugInfo`.
- **For a moment the world loads again,** once every 16,384 blocks. Music of a jukebox that is playing doesn't follow, and a chest that
  somebody else has open looks closed until they open it again.
- **Textures that vary by position,** as those of grass, can be turned another way after that.

For owners of servers:

- Resource packs that use the position of something (`query.position`) get what the client has, and so do extensions that read the packets
  of the client themselves.
- An extension that holds the camera at a place has to set it again after the chunks were loaded.
- Every player needs a bit more memory, also near 0/0, for the biomes and block entities that Geyserite otherwise forgets. With a large view
  that is up to a few MB in the End, and less in the other worlds.
- The [Erosion](https://github.com/GeyserMC/Erosion) plugin on the Java server isn't used with this.

## Tall worlds

A data pack can make a world up to 4,064 blocks high. Bedrock shows at most those from -512 to 512, and in the nether 128. Everything above
and below is missing for Bedrock players, and who goes there floats in nothing. With this they see it:

```yaml
extras:
  show-tall-worlds: true
```

The client still has the same number of blocks from top to bottom, but they follow the player: near the end of what the client can show, it
gets the heights around the player instead. Geyserite subtracts whole sections of 16 blocks from every height that it sends, and adds them
to every height that it gets. The Java server and its plugins don't notice.

**In worlds that fit, everything looks the same.** The only difference is that Geyserite doesn't use the
[Erosion](https://github.com/GeyserMC/Erosion) plugin on the Java server, as with `fix-distance-jitter`.

In a taller world the client gets the same as without the option until a player is 64 blocks from the end of what it shows. In an overworld
from -64 on that is at y = 448, and then the client has the 576 blocks around them. Whoever joins in between, above y = 336, has those at
once. It is the same as what happens far away from 0/0 with `fix-distance-jitter`: the nearest chunks come at once, the others within about
a second. If somebody needs other heights again within five seconds, for example in a long fall, those others can take some seconds longer.
Nobody falls or leaves their vehicle, and somebody who falls sees where they fall. While a chest or another window is open it waits, but
not longer than until 32 blocks are left. Then the window closes.

It also shows what is above the roof of the nether, where Bedrock otherwise has nothing. As every nether goes on there, it counts as a world
that doesn't fit, but nothing moves until somebody is at the roof, from y = 126 on. With `gameplay.above-bedrock-nether-building` the client
already sees that, and nothing ever has to move.

What players notice:

- **They see a part of the world.** From high up, the ground is missing if it is more than some 200 to 500 blocks below, and there is sky
  instead. The same is true for what is far above.
- **For a moment the world loads again,** once every 224 blocks up or down in a tall overworld, and more often in a world where the client
  has fewer blocks. A jukebox and a chest that somebody has open are as [far away from 0/0](#no-jitter-far-away), and so are textures that
  vary by position.
- **The coordinates are in another place** as long as the client doesn't have the lowest part of the world. They are above the hotbar then, as
  with `fix-distance-jitter`. Rarely that stays so at the ground, until the next teleport of at least 2,048 blocks.
- **It can be too bright.** The client calculates the light itself. What is above the heights that it has can't make a shadow, so a cave
  whose roof is not among them gets light from the sky.
- **Clouds are at another height,** as the client has them where it thinks that they are.
- **Entities outside of what they see** can still be there, such as a player far below who seems to float in the air.
- While they watch through the eyes of somebody else, the heights stay the same.

For owners of servers:

- The overworld of Bedrock can only be taller than from -64 to 320 if Geyserite knows it when the player joins. If a proxy sends somebody
  from a usual world to a server with a tall one, they have 384 blocks at once instead of 576. The end has 256 and the nether 128.
- Every player needs about 300 KiB more in a tall world with a view of eight chunks, for the biomes and block entities that Geyserite
  otherwise forgets. The blocks outside of what the client shows are in memory either way, as in Geyser.
- What is said there about `query.position`, extensions, cameras and Erosion is true for this option too.

Both options work together.

## Combat sounds

There is no option for the sounds of attacks, as Geyserite already has them. The resource pack of Geyser has those of a sweeping attack and
of a knockback, and Bedrock has the others itself. If you turned off `gameplay.enable-integrated-pack`, those two are silent.

## Where this comes from

The actions and the menu are ported from [GeyserPlus](https://github.com/leemwood/GeyserPlus), which continues GeyserExtras by LetsGoAway.
Capes and ears are ported from [ThirdPartyCosmetics](https://github.com/GeyserMC/ThirdPartyCosmetics) by GeyserMC. The idea for the tall
worlds is from [Hauteur](https://github.com/MaxLananas/MyHauteur) by MaxLananas. Thank you! All of them have the MIT license. If one of
these doesn't work in Geyserite, please [tell us](https://github.com/minekube/geyserite/issues) and not them.
