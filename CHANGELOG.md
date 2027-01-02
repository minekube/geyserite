# Changelog

## [0.5.2](https://github.com/minekube/geyserite/compare/v0.5.1...v0.5.2) (2027-01-02)


### Ported from Geyser

* entities - ambient effects are shown as ambient (Geyser df81d4070) ([#36](https://github.com/minekube/geyserite/issues/36)) ([5732348](https://github.com/minekube/geyserite/commit/5732348dfd45174a996a29b339e1a1bc26fbd63c))
* upstream - the pin stands at Geyser 790631a06 ([#32](https://github.com/minekube/geyserite/issues/32)) ([0a7db0e](https://github.com/minekube/geyserite/commit/0a7db0ead90921410a94a969436fc101b0aa3839))
* upstream - the pin stands at Geyser f7a31d183 ([#35](https://github.com/minekube/geyserite/issues/35)) ([d0da20d](https://github.com/minekube/geyserite/commit/d0da20da0d8db6adc23393747a6e5548f15d174f))

## [0.5.1](https://github.com/minekube/geyserite/compare/v0.5.0...v0.5.1) (2026-12-31)


### Bug Fixes

* dust, falling dust, enchanting tables, critical hits and totems look as in the newest Geyser ([#27](https://github.com/minekube/geyserite/issues/27)) ([aeb9ac6](https://github.com/minekube/geyserite/commit/aeb9ac6d1c98b6ed0f0699136e3d400b18c42971))

## [0.5.0](https://github.com/minekube/geyserite/compare/v0.4.1...v0.5.0) (2026-12-31)


### Features

* Bedrock players see and build at every height of a tall world ([#20](https://github.com/minekube/geyserite/issues/20)) ([c0c1332](https://github.com/minekube/geyserite/commit/c0c1332ab54589698618e068eaed1d656f3ace1d))
* tell the console about a newer version after the start ([#24](https://github.com/minekube/geyserite/issues/24)) ([147c22a](https://github.com/minekube/geyserite/commit/147c22a4bb23c52c21bb83905c62247c9a17870e))

## [0.4.1](https://github.com/minekube/geyserite/compare/v0.4.0...v0.4.1) (2026-12-30)


### Bug Fixes

* entities and vehicles come along when the 0/0 of a player moves ([#21](https://github.com/minekube/geyserite/issues/21)) ([d2fd0af](https://github.com/minekube/geyserite/commit/d2fd0af10a0b5eae479726a6a04805586a0f0790))
* let Bedrock players join Fabric servers with Floodgate every time ([#22](https://github.com/minekube/geyserite/issues/22)) ([586e968](https://github.com/minekube/geyserite/commit/586e96830a829878bd792f57b52c2601d9057d0b))

## [0.4.0](https://github.com/minekube/geyserite/compare/v0.3.1...v0.4.0) (2026-12-30)


### Features

* no jitter for Bedrock players far away from 0/0 ([#18](https://github.com/minekube/geyserite/issues/18)) ([52a8abc](https://github.com/minekube/geyserite/commit/52a8abcc80452d96b5e9b9255f4ed65ed97f267b))
* popular Geyser extensions built in: actions, a menu, capes and ears ([#16](https://github.com/minekube/geyserite/issues/16)) ([7d2046a](https://github.com/minekube/geyserite/commit/7d2046a77f8a8c7eafeee0d4b70762d5c3a9d424))


### Bug Fixes

* ask Mojang again for the texts of the game if the first download fails ([#19](https://github.com/minekube/geyserite/issues/19)) ([ba5124a](https://github.com/minekube/geyserite/commit/ba5124af42e20018cc336b39ce7412994ee89e21))

## [0.3.1](https://github.com/minekube/geyserite/compare/v0.3.0...v0.3.1) (2026-12-30)


### Bug Fixes

* compare the version with the releases of Geyserite ([#10](https://github.com/minekube/geyserite/issues/10)) ([7897b42](https://github.com/minekube/geyserite/commit/7897b42bdf27a34ba2c81aed5a7890a6fb1bad70))

## [0.3.0](https://github.com/minekube/geyserite/compare/v0.2.0...v0.3.0) (2026-12-30)


### Features

* plugins for Paper, Velocity and Fabric ([#6](https://github.com/minekube/geyserite/issues/6)) ([213b257](https://github.com/minekube/geyserite/commit/213b257ba0fd90b5b3346b5eea4bb3f7b136bfb6))

## [0.2.0](https://github.com/minekube/geyserite/compare/v0.1.0...v0.2.0) (2026-12-29)


### Features

* programs for Alpine Linux ([b79cdfc](https://github.com/minekube/geyserite/commit/b79cdfc17a0aaf226d47d165154091f986c434a8))
* say as JSON which Bedrock versions are supported, also as versions.json of each release ([197faaa](https://github.com/minekube/geyserite/commit/197faaa6283554b4bdcfbc7c94af97115ccd6f35))


### Performance

* a quarter less processor time on Alpine, as stacks end where they are known to ([5fa2096](https://github.com/minekube/geyserite/commit/5fa209662bd1f6d3ab5ad72b593a9154aa34c646))

## 0.1.0 (2026-12-29)


### Features

* port analyzer - bun run locks finds locks that can wait for each other for ever ([8b73d50](https://github.com/minekube/geyserite/commit/8b73d50b831e18c643ba02d10d667519340e10de))
* runs on Windows ([ae57098](https://github.com/minekube/geyserite/commit/ae570986ae82b045364db8fc58faf05de94e29fb))
* telemetry - an OpenTelemetry collector hears about players, logins and what each session used ([a3a13b7](https://github.com/minekube/geyserite/commit/a3a13b70c40c2969ddc18044e0594b38f46b6e21))
* telemetry - datagrams of both transports, what a collector rejects, and why somebody left in the middle of a login ([3891d4c](https://github.com/minekube/geyserite/commit/3891d4c6f53dec226d90eaebdd933cca40c9988f))
* telemetry - the page with all metrics, and an example with a collector and a dashboard ([b4d9e78](https://github.com/minekube/geyserite/commit/b4d9e78e50a24257efe663b3b5dd71f869b37a6c))
* tools - a login in the bytes of a packet is found, and nothing packed passes unseen ([c05a46e](https://github.com/minekube/geyserite/commit/c05a46ed0f27c2789ff3cd9021030521e1e3c28f))
* tools - the ids of every Bedrock version come from Cloudburst with one command ([105736c](https://github.com/minekube/geyserite/commit/105736ca623a2c10ddfd305ddad7142176e0de41))


### Ported from Geyser

* angles - the table of sines of Java, so directions and rotations are equal to the last digit ([7609e1f](https://github.com/minekube/geyserite/commit/7609e1fe29defd6bb62deee397172c853dd430de))
* auth - read the saved logins of Geyser for Java ([bc8a1bc](https://github.com/minekube/geyserite/commit/bc8a1bcfb0a9f457743353dfa8029cffc8d818d7))
* block events - a bell that is hit from above or below sends nothing ([2ee3129](https://github.com/minekube/geyserite/commit/2ee3129335ad376d869b1ea1706c5068cb2ffe2c))
* codecs - why the versions before 26.40 stay ([9f9fe46](https://github.com/minekube/geyserite/commit/9f9fe466f8a77c029e36160b50737ca6c63eb671))
* console - messages in the language of the server, and what Geyser can leave out of the log ([3a8348e](https://github.com/minekube/geyserite/commit/3a8348ed8830d3fa87c13601e3af715131734407))
* e2e - blocks are compared by what became of them, and the Java Geyser no longer kicks who holds something ([aaf475a](https://github.com/minekube/geyserite/commit/aaf475a96e9a253f2ae047599cac8697634f1663))
* e2e - drives vehicles, and compares waypoints by where they are ([bfb2b66](https://github.com/minekube/geyserite/commit/bfb2b66c02b79cacc981dd68b3690c43c5346d28))
* e2e - forms are compared field by field, and answers have time to arrive ([debadce](https://github.com/minekube/geyserite/commit/debadce59f72cf2121287e6efbdf4485b63951ca))
* e2e - items out of the creative menu have nothing extra, late corrections count, and the block scenes tidy up ([1b43f83](https://github.com/minekube/geyserite/commit/1b43f83ecccad00a477740849c62178eaf57e5d2))
* e2e - tells whether entities glide or snap ([5f16003](https://github.com/minekube/geyserite/commit/5f16003e457962e513d1ceb94f862ef688c88468))
* e2e - the comparison goes through nether and end, with the same rules in every world ([cdaa470](https://github.com/minekube/geyserite/commit/cdaa470b85af6d37bf5b49671d5491cc2ba3045a))
* e2e - the comparison has portals, block actions, dialogs, the sky and more scores ([72a9eed](https://github.com/minekube/geyserite/commit/72a9eed5eac40ce3c815fa4663918a933fa74391))
* e2e - the comparison has vehicles, Geyser's own forms and attributes through portals ([fd25103](https://github.com/minekube/geyserite/commit/fd251039a8b5bf0e1176529c7a47b5e3691f5fdf))
* e2e - what the creative menu shows gets there whole, and players start with nothing ([87ca0a0](https://github.com/minekube/geyserite/commit/87ca0a04fb4a32d1f67e44583caa2c2a80d2b926))
* entities - properties are sent at once, attributes at each respawn, and archetypes in the order of Java ([c8b331d](https://github.com/minekube/geyserite/commit/c8b331ddc109f180b57c81a5c7b2be4bbad1f74d))
* Geyser d34130ba1 - recipes through the recipe book, equal items stack, chests on jukeboxes ([87660c9](https://github.com/minekube/geyserite/commit/87660c955049533f84bba63e507bb110839a0ad4))
* inventories - furnaces, brewing stands, crafting and lecterns pass on slots that don't exist, as in Java ([0b57ba0](https://github.com/minekube/geyserite/commit/0b57ba09cd8372391520acdb8cf1428c1bec41fa))
* item tags - every Bedrock version has its own ([fa5d24a](https://github.com/minekube/geyserite/commit/fa5d24a364ce4b6e5139a1c9b1ac9dd2c2ede7c4))
* java protocol - a packet can stay compressed until it is needed ([9e4a71d](https://github.com/minekube/geyserite/commit/9e4a71de40785645eeb37df27d239b799212de91))
* memory - a chunk of the server is decompressed when it is its turn ([e3721a2](https://github.com/minekube/geyserite/commit/e3721a24a53c91e7a142f0273da591bc7c30dfe5))
* memory - a waiting packet of the server has no room for encryption keys ([b08f932](https://github.com/minekube/geyserite/commit/b08f932f169ce2a526335b11741eb47c28eed440))
* memory - less waits for the processor while the memory is short ([eeee785](https://github.com/minekube/geyserite/commit/eeee785e1042628457ca81f07b202018c606acfc))
* memory - what is on its way to all clients has one limit ([12c6873](https://github.com/minekube/geyserite/commit/12c6873929866795d7358c4928129fbc3c1b2945))
* memory file - its size can be set, and it leaves three quarters of the free disk to others ([f5f4e3d](https://github.com/minekube/geyserite/commit/f5f4e3dfae4d761157f88a44a871153fff144a73))
* nbt - empty lists keep the type of their entries, and unknown items in boxes are air ([0c302f8](https://github.com/minekube/geyserite/commit/0c302f8e2becd3566d5c0bad86c254a7529b56fb))
* nethernet - the statistics of a player tell what was sent again, the windows and gaps ([961520d](https://github.com/minekube/geyserite/commit/961520d9bb27bdfa90589313b62bb2e26bed9fae))
* performance - a move asks and locks once ([cfb6a8a](https://github.com/minekube/geyserite/commit/cfb6a8a12d514f6f15c5413edc5087f40c1318c3))
* performance - a skin is only compressed once for all who see it ([54c32fc](https://github.com/minekube/geyserite/commit/54c32fc9fee6aa551d1d26270671b11f56a9e2a5))
* performance - a skin is only compressed once for all who see it ([b3fb1cb](https://github.com/minekube/geyserite/commit/b3fb1cb29b1757203ac736382b5b6736d9444e00))
* performance - a slow client is sent as many chunks as it takes ([a1b0c13](https://github.com/minekube/geyserite/commit/a1b0c130b3f47e6b314b9d7f52286951d538ea31))
* performance - after a pause less waits for each client ([1f507af](https://github.com/minekube/geyserite/commit/1f507af2db0cefa399ccdd0f973ef3089cf901f9))
* performance - chunks that wait for a slow client and are useless by now are not sent ([895f2a2](https://github.com/minekube/geyserite/commit/895f2a2cb2484759e096653111722a60bb3646ac))
* performance - no table of translated chunks, and the statistics tell chunks from what waits for clients ([d6907e3](https://github.com/minekube/geyserite/commit/d6907e356a505bd549bbd5c5b282526a3f832364))
* performance - the air of a lost chunk is never remembered ([2c09261](https://github.com/minekube/geyserite/commit/2c09261cd0cc4f46e1ee4bc0aead7c21eede9d98))
* performance - the chunks of a crowd are compressed twice and not for everybody ([71c1966](https://github.com/minekube/geyserite/commit/71c19660369c5e690ce55b6fe324fb0e17a23d86))
* performance - the list of functions is recorded again, from the program of today ([4d5ab6d](https://github.com/minekube/geyserite/commit/4d5ab6dbc9c3fd81660839903d6cd8a324ed37a8))
* performance - the list of packets has no room for what a large one before them leaves out ([df3c4fc](https://github.com/minekube/geyserite/commit/df3c4fc7d1100cc6da67a9f386aec4f60e6cecf6))
* performance - whether there is a memory file is only asked if a client is far behind ([36d1820](https://github.com/minekube/geyserite/commit/36d1820be8eb76953f1db5da0619cfe3f9ecf8c8))
* physics - a box counts as empty with the tolerance of Java ([6216b02](https://github.com/minekube/geyserite/commit/6216b02c5ce8c0f5f68b582fb4b42bd61980f480))
* raknet - several sockets can share the port, as with Geyser.ListenCount ([3cdcc40](https://github.com/minekube/geyserite/commit/3cdcc40996e9d4987f54ff3438ec9d279b0dd1f3))
* resource packs - Java's order, no unused downloads on the disk, less memory and lenient manifests ([e78330a](https://github.com/minekube/geyserite/commit/e78330a1e9303947cf4934ab3ae130e08aba7b8b))
* spawn - only what changed about the player is told, as a real client joins without the rest ([5efe234](https://github.com/minekube/geyserite/commit/5efe234259ebebefdb579075350f85b2699448f0))
* texts - refuse what adventure 5 refuses ([e622680](https://github.com/minekube/geyserite/commit/e62268020cb2e6d3f35629c2144dd9259c6ce180))
* translator - a score text no longer shows a value that is sent along, as in Adventure 5 ([cc7a834](https://github.com/minekube/geyserite/commit/cc7a8341ecb7eddb9ba08a606e2a3cf29cd5e413))
* upstream - the pin stands at Geyser 1e292fe20 ([bbaab27](https://github.com/minekube/geyserite/commit/bbaab2775488ede41235210f8a0508fe55117a25))
* upstream - the pins stand at Geyser d34130ba1 ([eea9bdf](https://github.com/minekube/geyserite/commit/eea9bdfb6f85211c383f4aba046ede2b0fb7db60))


### Bug Fixes

* analyzer - headers that name a test of Geyser don't count as those of a newer version ([2d05a48](https://github.com/minekube/geyserite/commit/2d05a48c5268094e6f942aba70dfec10b3f03896))
* bedrock nbt - a field that may be missing can be written when it is there ([02dad50](https://github.com/minekube/geyserite/commit/02dad50b8824b0dcc0706c25d8fe56694ca9faeb))
* bedrock nbt - no hash that follows the random order of a compound ([d3abffa](https://github.com/minekube/geyserite/commit/d3abffaf494f5974723d8c8479a57eb3936236bb))
* benchmarks - a failed run says what the players said last ([1415e54](https://github.com/minekube/geyserite/commit/1415e54e7094a6c12f2ad6d63e7bf8a797a79132))
* benchmarks - a lucky search doesn't cost Java a larger limit, busy runs end after the third time, limits come first ([8e017df](https://github.com/minekube/geyserite/commit/8e017dfa70681372f34dcdc4d8201f0f944edf73))
* benchmarks - files that an earlier container has read count again ([f6b3a4b](https://github.com/minekube/geyserite/commit/f6b3a4b0fccfcfb493a5747c4fba63348fb15e66))
* benchmarks - Java gets a heap that is large enough for 100 players, and the search tries both collectors ([3b5685f](https://github.com/minekube/geyserite/commit/3b5685fcd6edccdc8c4159fda289fecf8e875618))
* benchmarks - sizes of images are measured one after the other ([06ae352](https://github.com/minekube/geyserite/commit/06ae352d428262dc2e34e1e21c35ab1fd65234ea))
* benchmarks - the files of geyserlite can be mounted, as its image has a short name ([b0b0c9c](https://github.com/minekube/geyserite/commit/b0b0c9c53fdeaaaa28bda981564d66f6bf6625fe))
* benchmarks - the folder of the proxy can be read for the page cache ([fb9fdda](https://github.com/minekube/geyserite/commit/fb9fdda7413d7824fac3df92a402385ebbb23f8a))
* benchmarks - the memory of a container on x86, where the status of a process has lines without a value ([afcee75](https://github.com/minekube/geyserite/commit/afcee75ec78b0ea7019c49f129dc1da114e8dc3f))
* chunk answers - a fast client that got its first batch late gets 20 chunks per tick again ([6145457](https://github.com/minekube/geyserite/commit/6145457886bd32e47768058c149b39bb2c44d633))
* chunks - what clippy says about the last changes ([c6b0c0a](https://github.com/minekube/geyserite/commit/c6b0c0a707388f0511df1ce7102521a6c69acd21))
* clicks - no block is in reach of a player whose position is NaN, as in Java ([f0ce43f](https://github.com/minekube/geyserite/commit/f0ce43f03da1fe4d50a5c1b4402b7c687ac1ef8e))
* clippy - the registry of the biomes already is a reference (WT-1) ([087deac](https://github.com/minekube/geyserite/commit/087deac29b840166a6c84dd99a5ac9e675c1e460))
* commands - a few endless commands don't take the parameters of all others, removed literals leave the memory ([306b484](https://github.com/minekube/geyserite/commit/306b4847e7161b8f48a3fee17c07ee9b7a5f8eab))
* commands - too many of them lose the most expensive parameters first, not everything ([355a373](https://github.com/minekube/geyserite/commit/355a3736bed8194f92e887996522457864c90950))
* config - the file says that this is Geyserite and where to report problems ([5ceebc8](https://github.com/minekube/geyserite/commit/5ceebc8bba838edd76b71b6dde52b0d64c6c59d2))
* deadlock detection - the file says why Java has nothing like it ([e25d2cb](https://github.com/minekube/geyserite/commit/e25d2cbe847c0fcc7034da09dc61c7e4b6164ab3))
* dependencies - zip 9.10.0, as 9.10.1 is only four days old ([618694a](https://github.com/minekube/geyserite/commit/618694ad53cf45f47b466dad543107fa0d30c6a2))
* **deps:** jsonwebtoken 10, which only reads the keys of Microsoft ([513edf7](https://github.com/minekube/geyserite/commit/513edf75d94425e19a3bf2fb5ce64179f3f45e76))
* **deps:** tokio-tungstenite 0.30, hashbrown 0.17, darling 0.24 and criterion 0.8 ([92416bd](https://github.com/minekube/geyserite/commit/92416bd122c9cac6447f3852e864accadaa04f1f))
* e2e - items that are thrown and holes in the ground no longer count as differences ([4def32f](https://github.com/minekube/geyserite/commit/4def32f36cf9ed0149b0816465475730c038b89d))
* e2e - nobody picks up the broken bed ([ab09a33](https://github.com/minekube/geyserite/commit/ab09a33b5bc961ee666f425b85b2d007374514ca))
* e2e - nobody stays dead for the scenarios that follow ([907f557](https://github.com/minekube/geyserite/commit/907f557fa0c37f5bc5b34d80ea768cf447147792))
* e2e - the actions of blocks no longer depend on what falls out of them ([8d25c2f](https://github.com/minekube/geyserite/commit/8d25c2f9739d14ad031f194d67089da5ab7ad51a))
* e2e - the gate stands in loaded chunks, and Alex leaves with their skin ([a67c206](https://github.com/minekube/geyserite/commit/a67c2065f8ab43ae642196e27b48d00b52745a58))
* e2e - the scenarios stay away from the chunk that crashes Paper ([b00419d](https://github.com/minekube/geyserite/commit/b00419db793a86c20fcb8ed418f7fd59ea5e0b4a))
* effects - they are removed in the order of Java when the dimension changes ([d5fbbd9](https://github.com/minekube/geyserite/commit/d5fbbd9ae300a6eb71b1752337c4ac6ca168fb96))
* entities - mobs and minecarts glide on clients since 26.40, as in Java ([f6c3a43](https://github.com/minekube/geyserite/commit/f6c3a432453b77e85942313dde142c401a9b43cd))
* entities - mobs and minecarts glide on clients since 26.40, as in Java ([cb75db3](https://github.com/minekube/geyserite/commit/cb75db3212bc518ec1a6898eb40334fdc58b2b03))
* entities - the painting alban is shown, though the server does not say which one it is ([877c4ab](https://github.com/minekube/geyserite/commit/877c4ab470a58886e802e7206d946a608995cca3))
* events - the handlers of an extension are dropped once the event bus is free again ([d204251](https://github.com/minekube/geyserite/commit/d20425171d2f2ea69b639568e431aecb925b19cb))
* extensions - an API version with a huge number is invalid, and no panic ([9839dce](https://github.com/minekube/geyserite/commit/9839dce0c2bfc7c38e10ce607e55929913e87277))
* harness - the first chunks come a tick after the login, as from a real server ([e15deaa](https://github.com/minekube/geyserite/commit/e15deaa6e3b00d75c9800d584b29116be0c51ac8))
* heads - a profile without a name is not complete, as in Java ([b2a3b07](https://github.com/minekube/geyserite/commit/b2a3b07162c4f62d88677f86b2b42bfe1d782c2a))
* heads - nobody asks Mojang about a profile with a name and an id, as in Java ([d559462](https://github.com/minekube/geyserite/commit/d55946244372d665f05fbdd60e21af4eea2df328))
* hostile test - it also runs on macOS, which has no /proc, and clippy is quiet ([a1cf69a](https://github.com/minekube/geyserite/commit/a1cf69a7524dd77db6c2e6e9e116b2609d79d527))
* hostile test - it counts open files after the first downloads and compares memory that is steady ([a13ca26](https://github.com/minekube/geyserite/commit/a13ca267a8d7d67ac3c3bc0fc34c80a550491809))
* hostile, live - a deadlock names its functions without debug information, too ([842cae3](https://github.com/minekube/geyserite/commit/842cae3bf16c01fb47cb0642a05923dbe4342a53))
* inventories - a bundle isn't emptied into a slot that doesn't exist either, and 31 is the result of a crafting table ([ad5ac19](https://github.com/minekube/geyserite/commit/ad5ac197a23a3b4ce1840f9c6c673d1d7459da25))
* inventories - a slot before the first of a container is refused, as Java fails there ([b5ac77f](https://github.com/minekube/geyserite/commit/b5ac77fc9018c1fa3056d00136b015304aebed94))
* inventories - clicking on an empty flower pot no longer refreshes a slot, as in Java ([112c371](https://github.com/minekube/geyserite/commit/112c3711b61f36b618aafc575211e2db588dbe9c))
* inventories - clicking on an empty flower pot no longer refreshes a slot, as in Java ([9dd4388](https://github.com/minekube/geyserite/commit/9dd438856ebe0f4420c18852dab25e259f914fc9))
* java connection - every pause of the reader counts as one, whatever it waited for ([c814481](https://github.com/minekube/geyserite/commit/c814481b1fadf72506c613617532307f250c0241))
* java connection - who is busy for a moment in every tick isn't behind the server ([6856869](https://github.com/minekube/geyserite/commit/68568694aaa55c2352e3f3c09926121ba00c16d2))
* joining - every version gets the empty jigsaws, as in Java ([7195a3e](https://github.com/minekube/geyserite/commit/7195a3e42b72a4478bc10ad1d16e80a64cf44815))
* joining - every version gets the empty jigsaws, as in Java ([b4714c9](https://github.com/minekube/geyserite/commit/b4714c91bf67a350b5a7077525875de07178ed25))
* live scenes - the ghast is where it sees the player ([38e22ea](https://github.com/minekube/geyserite/commit/38e22ea121b18c4b62ff536171e02a06801a4ac1))
* live scenes - what the server does by chance doesn't fail them anymore ([132bd75](https://github.com/minekube/geyserite/commit/132bd751dbd562e9086470d4bb74b793686fb1a8))
* live test - a container is only opened once the last one is gone ([9d42fd4](https://github.com/minekube/geyserite/commit/9d42fd45999bf37e2c80fa80d9ccdc516518a868))
* live test - a shield in a request has its ticks, as the original can not read it without them ([b4819df](https://github.com/minekube/geyserite/commit/b4819df5d9cbf910c1172dd246098253a062c1a2))
* live test - a zombie is dressed in one tick ([80dc765](https://github.com/minekube/geyserite/commit/80dc765ed03cd5c040660fd2e2530dc1848390ba))
* live test - an empty list is written like every other one ([0dfdd45](https://github.com/minekube/geyserite/commit/0dfdd45964cf4a62dd3df7aa19355451cc58e75f))
* live test - an enchanting table without bookshelves does not always have three options ([628d6e4](https://github.com/minekube/geyserite/commit/628d6e4b54bf174628c56e4d30e6275e9d99e40c))
* live test - every_block takes its blocks away also when it fails, as they fell to where others play ([afcb407](https://github.com/minekube/geyserite/commit/afcb407561623f0abb783160bcac44054a54812d))
* live test - other names of a command count, the second proxy has the texts of the game, and a missing form says which came instead ([2109645](https://github.com/minekube/geyserite/commit/210964563a42cf692b99cb9ca5e7f612fcfb2fa3))
* live test - the hook is cast to the south, and only a loud splash is a bite ([93fdab4](https://github.com/minekube/geyserite/commit/93fdab430107f7c8dc7a0b6b99054b3cced4fec5))
* live test - the sign knows where the player looks, and the second proxy has all downloads of the first one ([1afe469](https://github.com/minekube/geyserite/commit/1afe469829000823bf4b427988009cc590e69f1c))
* live test - who joins has the attributes of a new player again ([b0f7fcd](https://github.com/minekube/geyserite/commit/b0f7fcda1d532760b921409a3e68aff4135bf9a4))
* live tests - a rider has no place of its own in the looks, as it is drawn on its vehicle ([f7b9fd5](https://github.com/minekube/geyserite/commit/f7b9fd58df34876377a1b60332827f03aac46905))
* live tests - an item that is given is the new one, not the one before ([34f10b2](https://github.com/minekube/geyserite/commit/34f10b2638f83c883d63f0f194f4ebd44a11c5b2))
* live tests - the anvil is only clicked again once the sword is back ([881831b](https://github.com/minekube/geyserite/commit/881831b04676ca2879944a0a5cf4cb4bc42cdecd))
* live tests - the server tells once a second which advancements are gone ([21aacaf](https://github.com/minekube/geyserite/commit/21aacaf7e60e83c32c30d9e5c0afd91803c2c337))
* live tests - the smithing table is only clicked again once the template is back ([fd65d18](https://github.com/minekube/geyserite/commit/fd65d183330504969b485b05ed85bf6e670c418f))
* locks - none is held while something is done with what was behind it ([ac15163](https://github.com/minekube/geyserite/commit/ac1516382a25d0297e75ff974ac6d6bff6a1486a))
* log - a dialog that the server sent wrong can't make up lines of the log ([8f651a4](https://github.com/minekube/geyserite/commit/8f651a45970ef2d0ba76000c6eb6f26d0c473eaa))
* log - texts of players are cut after 1 KiB, and their control characters are escaped ([fea6c9f](https://github.com/minekube/geyserite/commit/fea6c9f1f053e644aa2616f885974ee7c2d3a419))
* log - the error about a dialog of the server has an end and no line breaks ([43eafce](https://github.com/minekube/geyserite/commit/43eafcec84e99c6481a732b1ab3515b26249adea))
* log - the warning about a packet violation says how much of it the debug mode shows ([5b0b27a](https://github.com/minekube/geyserite/commit/5b0b27a305c3b5f540464a3f86987e63ae68bae5))
* mappings - files are read as leniently as Gson does, and don't have to be UTF-8 ([f72bc1f](https://github.com/minekube/geyserite/commit/f72bc1fcf1d67b820f50d427e70c71f05e86eca3))
* mappings - files are read as leniently as Gson does, and don't have to be UTF-8 ([b4d3fa3](https://github.com/minekube/geyserite/commit/b4d3fa36ce3cfd532aa0022501781f3200574775))
* memory - a last batch that isn't stored yet doesn't wait for the processor ([ecdd354](https://github.com/minekube/geyserite/commit/ecdd354352bcb645795d4c980174a2869d330fe2))
* memory - messages that are not complete get no more than 1 MiB while free memory is given back ([2f45bbe](https://github.com/minekube/geyserite/commit/2f45bbebc9746124a9af86342e301fc5b3fc3934))
* memory - nobody gets more than what is left for all clients, with the ping of now and nothing for who is gone (OW-1 to OW-3) ([37b5c60](https://github.com/minekube/geyserite/commit/37b5c60f45a22c1c5c5e36ae30c34a1bbd7b5ca8))
* memory - one player has at most two of the 16 places ([2bf46b7](https://github.com/minekube/geyserite/commit/2bf46b78a0fc5a917d53fb2b5000fafb9c125730))
* memory - who is busy with their own packets isn't behind the server ([f1c3b32](https://github.com/minekube/geyserite/commit/f1c3b328ad2fb5a34e184c4affdecebcc416a417))
* memory test - a player whose first answer the original forgets gets the other chunks as well ([d48d04a](https://github.com/minekube/geyserite/commit/d48d04a80200330fedfe6946aa995b32bf0a3e78))
* merge - an import that nobody uses anymore ([e9b9b6f](https://github.com/minekube/geyserite/commit/e9b9b6f4c2c0e777ca4c3448f5548395d85af01a))
* merge - the memory and slow line tests compile again ([c443d5c](https://github.com/minekube/geyserite/commit/c443d5c35aaf951cdaec94a13f8f93d9c99c908c))
* merge - the session adapter compiles again ([82387ef](https://github.com/minekube/geyserite/commit/82387ef2c10f94804ea07b7c68b24eebc37e6f53))
* merge - the short form of a text comes from the texts ([0883235](https://github.com/minekube/geyserite/commit/08832357eedb9fba6572713390a7621070637852))
* merge - the skin uploader is asked where it is now, and what is dropped is really stored in the tests ([5629d6c](https://github.com/minekube/geyserite/commit/5629d6ca2427d9dded4d06b4af6fa51b93cc6873))
* merge - the slow line test compiles again, and a test has no result that nobody uses ([2617949](https://github.com/minekube/geyserite/commit/2617949c119a604e1e2d19d8d18339140b3ca642))
* merge - the work of a packet has its room once, and the oracle knows that the answer for chunks waits ([cc75324](https://github.com/minekube/geyserite/commit/cc7532482ecd3c03006aad55f0c69be43d98d3c1))
* mounts - the client doesn't get the number of slots, as in Java ([b862380](https://github.com/minekube/geyserite/commit/b862380109be33b64fc4e4419c13dacfe72ef0bd))
* movement - after a position of NaN in a vehicle the next real one counts, as in Java ([e01b3ff](https://github.com/minekube/geyserite/commit/e01b3ff8df077656765154766cbc598aaa10aea6))
* nethernet - what is sent after a quiet moment no longer counts as lost at once ([0b79783](https://github.com/minekube/geyserite/commit/0b79783a2e43f341f81907067e954a8c1b3ac79e))
* network - a client that keeps us busy can't take longer than a minute to log in ([25e3968](https://github.com/minekube/geyserite/commit/25e3968b66f130df0b2022cfd15302a0ca3db87a))
* network - a keep alive packet no longer waits behind a pause that brings nothing ([97a9ff3](https://github.com/minekube/geyserite/commit/97a9ff3e6e15a92171dbdedf2b089cbca0571167))
* network - a server is not read for 5 seconds at a time at most, not 10 ([15a62f9](https://github.com/minekube/geyserite/commit/15a62f948fe9b3e6a484c7e07839d1a3acdd1fde))
* network - no packet has an id of another state if an extension handles packets (JP51) ([ea7976b](https://github.com/minekube/geyserite/commit/ea7976b7b199e18d6eea44efe31cbf31e4ab5ab1))
* network - say when joins are refused because players share the address of a proxy ([c23595f](https://github.com/minekube/geyserite/commit/c23595fe224ccd87d8019d8e82629c80b0529de3))
* network - storing what waits for a slow client lets its transport go on ([3262160](https://github.com/minekube/geyserite/commit/3262160ddcca67127a6dd05bb618c669cdbc737b))
* network - what may be on its way to a client no longer raises its own limit ([61e1ed6](https://github.com/minekube/geyserite/commit/61e1ed6d451943d259f6de7c72827cd352b879bb))
* outbox - batches are small as soon as somebody could get less than usual, not only when all of the room is used (Z15-3) ([a9c3d17](https://github.com/minekube/geyserite/commit/a9c3d173fc301d8227cad5b714dd69b1a1e777cc))
* performance - most skins are found, also if there is no room for all of them ([884da85](https://github.com/minekube/geyserite/commit/884da85bd81c1693c2647617db2984f9762d89b6))
* performance - what a crowd needs stays in memory only, and makes room when it moves on ([77c48f9](https://github.com/minekube/geyserite/commit/77c48f9bdb5babaa429a71df1ed49c41a2c0f89b))
* port analyzer - a call that is no lock of ours is explained for one file, not for every function with that name ([3803acd](https://github.com/minekube/geyserite/commit/3803acd27fd7478f30cdbea53b21df601204b082))
* port analyzer - the check for locks knows the block of a variable, and asks for every lock it can't place ([d5ece48](https://github.com/minekube/geyserite/commit/d5ece48d65914b7e13377f3bf4994417f91df631))
* port analyzer - the variable of an if let ends before its else ([3717b8d](https://github.com/minekube/geyserite/commit/3717b8d88fe20ab2ad5f156adcad64bc94ad6b34))
* raknet - after a gap an acknowledgement still counts, a small message lets its datagram go, and no MTU above what is read (LA-2, LA-3, HT-1 to HT-3, OW-4) ([f7d69a0](https://github.com/minekube/geyserite/commit/f7d69a03d47c96a9018cbcd76896585addb477ce))
* raknet - datagrams that are larger than any MTU are ignored, as one byte could keep 64 KiB ([a5a5fbd](https://github.com/minekube/geyserite/commit/a5a5fbd5127ec1fc67c3487fa347b8318ac20429))
* raknet - only allowed proxies tell the address of a client, so nobody else uses up the room for them (Z15-2) ([4a780dc](https://github.com/minekube/geyserite/commit/4a780dc051b01be7b7fbc765a720bbb64bc43f8d))
* raknet - says where the acknowledgements differ from Java, and the merged tests compile without warnings ([818bafd](https://github.com/minekube/geyserite/commit/818bafd994be5e841f85d5752dcc7923a2dec99c))
* raknet - the client of the tests doesn't give up if the session begins before the last reply ([24a740e](https://github.com/minekube/geyserite/commit/24a740eda1ad9fe26c07339ae0564f72c5efe624))
* raknet - the first ping of a session comes after the reply that opens it ([24fe3ab](https://github.com/minekube/geyserite/commit/24fe3ab6a4d9c4c75488b9f45e764df05b911b3c))
* release - the order of the functions also works without LTO, and says so if it doesn't work ([cdbc9da](https://github.com/minekube/geyserite/commit/cdbc9dad112428fdc4b96306a944bec74d0611df))
* resource packs - a chunk is only read when the client has room, also if too much waits for all players ([84bc076](https://github.com/minekube/geyserite/commit/84bc0760393e4dcc9a5a539c96f6491a1951164a))
* resource packs - the answers to a prompt have one enum and a test that runs them ([81af975](https://github.com/minekube/geyserite/commit/81af975e5638681b6e2e13bf67cef1ff47f3c136))
* resource packs - the answers to a prompt have one enum and a test that runs them ([833963c](https://github.com/minekube/geyserite/commit/833963c5f00348b27c5a6ee7f981c000b9fa5d07))
* saved logins - a file of somebody else isn't emptied, and a broken one is kept ([7d8a3bb](https://github.com/minekube/geyserite/commit/7d8a3bbae107495cab0e746be3bafba221176366))
* session - a player who leaves can join again ([34bb403](https://github.com/minekube/geyserite/commit/34bb403050001a4ada144538c5a800b6eabc07e7))
* session adapter - an import that nothing needs any more ([de57097](https://github.com/minekube/geyserite/commit/de57097d5f774846169df76d36c2962f6eecaa36))
* sessions - the connection of a player isn't locked while their session ends ([68dd35c](https://github.com/minekube/geyserite/commit/68dd35c5a7d4471db8ed91d3abd89df60271cd6f))
* shared blocks - who joins some chunks behind somebody else finds the small ones as well (Z15-1) ([eb49be4](https://github.com/minekube/geyserite/commit/eb49be4e85c3affaa896b5597c918a2a46b6522e))
* signaling test - the answer that has to come may take its time ([f8eb7b9](https://github.com/minekube/geyserite/commit/f8eb7b9ea690ba492a9070f36029f5f55697327c))
* skins - only the profiles of players are checked as a whole, errors don't repeat what the server sent ([e777696](https://github.com/minekube/geyserite/commit/e777696be28a42c99430e5bdfd8f363b970ed2c8))
* skins - only the profiles of players are checked as a whole, errors don't repeat what the server sent ([70da519](https://github.com/minekube/geyserite/commit/70da51928a3521e5bc5c6d16223908e11974c9e0))
* skins - textures written by hand are read as in Java, one without a url doesn't spoil the others ([b1bfb7c](https://github.com/minekube/geyserite/commit/b1bfb7cbda3c8a3ea849fbc7b26284ffb7f9eead))
* skins - textures written by hand are read as in Java, one without a url doesn't spoil the others ([a985d07](https://github.com/minekube/geyserite/commit/a985d079ed9667e8f3c0173670453e3de722daa5))
* skulls - a name from the configuration isn't cut in the middle of a character ([18dfa37](https://github.com/minekube/geyserite/commit/18dfa37a2aa641eb8b08491d65e7f71acb4dab37))
* sounds - a place is rounded down, as in Java ([44f4947](https://github.com/minekube/geyserite/commit/44f4947a7db942cd70312791d8b30c22d9d36088))
* swarm - a join that is tried again counts from the last try ([43ff7b2](https://github.com/minekube/geyserite/commit/43ff7b266e3ef485f34b5e9113fc8d0d05d86bc5))
* swarm - patient while many join on a busy machine ([cfb87db](https://github.com/minekube/geyserite/commit/cfb87db5377585daf9d4d585ab58b12e22547627))
* test - a login that Floodgate loses on Velocity, and pings while Velocity starts ([2e9ecf2](https://github.com/minekube/geyserite/commit/2e9ecf2ff5faafcf9e05c5297762c761b1e2d021))
* test - a scene does not begin with what a mount of the last one dropped ([5f06187](https://github.com/minekube/geyserite/commit/5f0618765474ca99dc6d53c717cde05a8cfb717c))
* test - only the word of the server says how many banners are left in a loom ([9c6cc69](https://github.com/minekube/geyserite/commit/9c6cc6953002bba3650bc9131c7d487c5ee59e38))
* test - the size of an interaction entity comes after the entity ([b9849c7](https://github.com/minekube/geyserite/commit/b9849c789cfef30609f3827857611d84ec1a24ce))
* test - the sockets that are full are counted too, and how many datagrams come and go ([807b924](https://github.com/minekube/geyserite/commit/807b924ea0973e3e99740594b67771029623ab8d))
* test - twenty players can play for minutes again ([7b14d66](https://github.com/minekube/geyserite/commit/7b14d66322f5a3d05305a4548b3dc309fb1371cf))
* test client - the answer to an item request has its own name ([2922e4c](https://github.com/minekube/geyserite/commit/2922e4c6a5174565d4475a278e7b40b7677a6430))
* test client - the check for doubled arms has no warning ([3392569](https://github.com/minekube/geyserite/commit/339256972808080e300cf0d0e7c53b100bfbc2bf))
* test client - the check for doubled arms has no warning (allow, as expect is not fulfilled in a macro) ([32a14c8](https://github.com/minekube/geyserite/commit/32a14c8d09e8240685bb04b0e0675fda02df4386))
* test client - what the player rides is known again, and a packet with two arms does not compile ([e0080a5](https://github.com/minekube/geyserite/commit/e0080a5868d47648251dffe7accaf117d7b88d47))
* test client - who stays on a vehicle keeps the place that the proxy sent, and the tools name the rules that are there ([db87011](https://github.com/minekube/geyserite/commit/db87011453b24124e5c6e19f1ad415bc4095163f))
* test harness - riders are where their vehicle was, and live scenarios wait for the answer to a teleport ([ee67702](https://github.com/minekube/geyserite/commit/ee67702164230a43a45438f2ab2fe737862ec552))
* test harness - the type of a number that clippy's change left open ([3e44436](https://github.com/minekube/geyserite/commit/3e444365dcfc92d31cba92a69e7ff14b31b0b84f))
* test harness - what clippy says ([8e76372](https://github.com/minekube/geyserite/commit/8e76372a5c186ae5431f0afd77655fd20c21d9ac))
* tests - a color with a # does not end the text around it ([3d1b2c6](https://github.com/minekube/geyserite/commit/3d1b2c639559f74bc03e8d7022e587d32f735cbc))
* tests - a hostile client may be sent away before its second packet ([9f04864](https://github.com/minekube/geyserite/commit/9f04864d6756fd722cd246d246b23de3319df6e0))
* tests - a mob costs one allocation more if another test listens to spawned mobs ([1ed3aef](https://github.com/minekube/geyserite/commit/1ed3aefa4fdd50c25f1b8795a7501faa6bdefc67))
* tests - a NetherNet client that leaves while it is busy really leaves ([352a590](https://github.com/minekube/geyserite/commit/352a590847c3b135956fb9ce86cafc29ebc73b8d))
* tests - a number that looks like pi stopped the lints of the whole workspace ([3ce3072](https://github.com/minekube/geyserite/commit/3ce3072cb79fd012bb49d7a53303541569c16c22))
* tests - a player gets answers while what a slow client gets is compressed ([120e669](https://github.com/minekube/geyserite/commit/120e669b2e96fe06d984ee2ccfc11191994482e6))
* tests - a section of a chunk that is not there is air ([fb77acc](https://github.com/minekube/geyserite/commit/fb77accb88ed28fb48df30ca03de1e41334454f2))
* tests - a spectator gets the speeds of the server, and turning a head to where it is sends nothing ([1c2a8c9](https://github.com/minekube/geyserite/commit/1c2a8c963c08d4ad22c843c87bd7ce32229bb937))
* tests - chunks for a slow client have some bytes around them ([b1645db](https://github.com/minekube/geyserite/commit/b1645db4f83c42cf9ec509bf0a7bc752ce697487))
* tests - chunks for a slow client have some bytes around them ([fc82b81](https://github.com/minekube/geyserite/commit/fc82b819d19b2047038018d5aad132fe469c7118))
* tests - hostile clients finish the login before they send packets in the wrong phase ([621499e](https://github.com/minekube/geyserite/commit/621499ed3897ec1426173280c137c81ba60776b1))
* tests - nobody_has_many_places doesn't run next to the test that takes all places ([feb51c2](https://github.com/minekube/geyserite/commit/feb51c22b1bed676dbb340001d5f1bc9ddcbc70f))
* tests - the batch on its way to a slow client counts twice for a moment ([9ef2eb5](https://github.com/minekube/geyserite/commit/9ef2eb520c774ff337ab3084fdd6138783d2d6c4))
* tests - the limit of resource packs is measured when no chunk counts twice ([94afaf2](https://github.com/minekube/geyserite/commit/94afaf2782c2ea0e23b41a9b0f20a7ec4eddedee))
* tests - the skin of the second player is only converted once the watcher knows them ([2dad3c4](https://github.com/minekube/geyserite/commit/2dad3c45f4658fdadbd6d50f74864d3a01fa231e))
* tests - the test of the saved logins names Duration as the rest of the file ([b2afeed](https://github.com/minekube/geyserite/commit/b2afeed742a676c557fb1e0413a095e7a738cea1))
* tests - the tests of the session adapter compile again ([f177af3](https://github.com/minekube/geyserite/commit/f177af3c4d9f89175207d34a489e77a96ba2d388))
* tests - the tests of the session adapter compile again ([ed0b6ca](https://github.com/minekube/geyserite/commit/ed0b6ca5066bf700538d5098de7f78b3e8405c24))
* tests - what a mob allocates is counted in a process of its own, and two files say that Java has nothing like them ([d7aa17e](https://github.com/minekube/geyserite/commit/d7aa17e3c371908572f727763e45f424858cca57))
* tests - what clippy finds, without breaking calls of newer code ([6cc4dd7](https://github.com/minekube/geyserite/commit/6cc4dd7beaa860dba9fb018950701e4dc0b508c3))
* tests - what surrounds a chunk counts for the most that waits for a client ([deb29cc](https://github.com/minekube/geyserite/commit/deb29ccaa5168699ddfb0064e643cddf077bb744))
* tests - whoever changes the server doesn't sit on a horse anymore, so the test client walks again ([aec902f](https://github.com/minekube/geyserite/commit/aec902f9af8f8231bb20dd3c56e7a113143c491c))
* tools - what makes the tables of the binary counts as a port, though only tests compile it ([0fd1e05](https://github.com/minekube/geyserite/commit/0fd1e05294fe5c3285e46c97e75111e8fd9083f2))
* vehicles - llamas with a saddle walk where the player wants, as in Java ([bb220bc](https://github.com/minekube/geyserite/commit/bb220bcd96bd77c049ef5a7b2e9c79f963142e36))
* vehicles - llamas with a saddle walk where the player wants, as in Java ([e142812](https://github.com/minekube/geyserite/commit/e142812629f1d5882b6255716e519cfe13f0f977))
* vehicles - the comment no longer says that llamas are left out ([10a7846](https://github.com/minekube/geyserite/commit/10a784699ec96d5226a4b2d6239527fda756958f))
* vehicles - the comment no longer says that llamas are left out ([3507eeb](https://github.com/minekube/geyserite/commit/3507eeb1306bb35f7cfbc1f1e641745c5d2a4008))


### Performance

* benchmarks - 2.5 hours that can go on after an interruption, with 20 and 100 players in one container ([abbe886](https://github.com/minekube/geyserite/commit/abbe886620f4171c8e9a031cd5963bdd88b06c2f))
* benchmarks - an ordinary and a heavy scene, a longer warm-up and a fair search for the smallest limit ([b1c49f7](https://github.com/minekube/geyserite/commit/b1c49f729b4324ef2a1e959fd1549a58247fb431))
* java connection - with little memory the kernel keeps less while a player only walks around ([d1988a2](https://github.com/minekube/geyserite/commit/d1988a26148d18d526235b189578526313fdd835))
