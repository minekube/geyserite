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

## Combat sounds

There is no option for the sounds of attacks, as Geyserite already has them. The resource pack of Geyser has those of a sweeping attack and
of a knockback, and Bedrock has the others itself. If you turned off `gameplay.enable-integrated-pack`, those two are silent.

## Where this comes from

The actions and the menu are ported from [GeyserPlus](https://github.com/leemwood/GeyserPlus), which continues GeyserExtras by LetsGoAway.
Capes and ears are ported from [ThirdPartyCosmetics](https://github.com/GeyserMC/ThirdPartyCosmetics) by GeyserMC. Thank you! Both have the MIT
license. If one of these doesn't work in Geyserite, please [tell us](https://github.com/minekube/geyserite/issues) and not them.
