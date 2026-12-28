# geyserite-minecraft-auth

Logs a player in to Minecraft: Java Edition with their Microsoft account. It asks for a code that the player enters in their browser, gets
the tokens of Microsoft, Xbox and Minecraft with it, renews them, and reads and writes saved logins.

**This crate is under the LGPL, not under the MIT license like most of Geyserite.** It is a part of
[MinecraftAuth](https://github.com/RaphiMC/MinecraftAuth) by RK_01/RaphiMC and contributors, whose license is the GNU Lesser General Public License,
version 3 or (at your option) any later version. The texts are [LICENSE](LICENSE) (LGPL) and [LICENSE-GPL](LICENSE-GPL), the GPL that it builds on.

- **Original:** MinecraftAuth 5.0.0, commit [e78c8b7](https://github.com/RaphiMC/MinecraftAuth/tree/e78c8b735b7cfc142b4a6f547d39ce1d71a170f4),
  Copyright (C) 2022-2025 RK_01/RaphiMC and contributors
- **Changed by Minekube in 2026:** translated from Java to Rust, and only what Geyserite needs. The login with a code is there, but not the ones
  with a password, a window or a web server, and neither the login of Bedrock Edition nor Realms, PlayFab and the certificates of players. Saved logins
  have a form of their own, those of MinecraftAuth 4 and 5 are read as well. `src/lib.rs` names the Java class of each part.

It knows nothing of Geyserite: the application that asks (`MsaApplicationConfig`) comes from `geyserite-core`, which also
decides when a player has to log in. That part is ported from Geyser and under the MIT license. Please keep it that way, so that code of MinecraftAuth is
only here.

To build Geyserite with your own version of this crate, see [docs/building.md](../../docs/building.md#with-a-changed-geyserite-minecraft-auth).
