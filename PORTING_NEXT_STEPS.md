# Geyserite porting handoff

Last updated: 2026-08-21

This document preserves the state and conclusions of the Bedrock 26.2/Java 26.2
porting session. It is a handoff, not a claim that the complete Geyser port is
finished.

## Scope and repository state

- Only Geyser Standalone, `core/`, and core-required `api/` code are in scope.
  Platform bootstraps such as Spigot, BungeeCord, Velocity, Fabric, NeoForge,
  and ViaProxy remain excluded.
- The completed session was pushed to `main` through commit
  [`e47b43825`](https://github.com/minekube/geyserite/commit/e47b43825).
- The upstream Geyser submodule is pinned at
  `506f8b179dea920dc7209f99c92d3f1f0262991c`. The Rust code is ahead of it: Geyser
  26.4 (`d34130b`) is being ported, and the pins move once that is complete.
- Much of the session initially targeted Geyser `fac896ef3`. Analyzer output now
  reflects the newer checked-out upstream, so its `readyToPort` list must not be
  treated as a clean list of omissions from the earlier target without checking
  the Java commit and the consolidated Rust implementation.
- Generated analyzer reports under `tools/port-analyzer/output/` were refreshed
  but intentionally not committed.

## What landed

### Bedrock protocol and 26.2 registries

- Versioned v924/v944/v975/v1001 block and item palettes, exact resources, and
  per-protocol registry selection.
- Chaos Cubed conversion for sulfur/cinnabar blocks and items on the protocol
  versions that require it.
- v975/v1001 codec boundaries, including network item descriptors, equipment,
  StartGame, BossEvent, LocatorBar/PartyInfo-related structures, and new packet
  registrations.
- Six inbound editor packet families with their versioned serializers and
  dispatch: block/entity pick, book edit, command block, structure block, and
  structure template request. Structure template request/response IDs were
  corrected to 132/133.

Representative commits:

- [`3d1897c50`](https://github.com/minekube/geyserite/commit/3d1897c50)
- [`3ae902098`](https://github.com/minekube/geyserite/commit/3ae902098)
- [`2682e455c`](https://github.com/minekube/geyserite/commit/2682e455c)
- [`8fcfba220`](https://github.com/minekube/geyserite/commit/8fcfba220)

### Blocks, entities, vehicles, and world behavior

- Bed block-entity tags are synthesized for both chunk translation and individual
  block updates, fixing invisible/incorrectly colored beds.
- Custom block mappings are live through the standalone registry stages, including
  palette substitution, StartGame block properties, exact FNV ordering, and
  multiple collision boxes.
- Custom Entity API foundations, canonical definitions, properties, mutable
  lifecycle events, spawn hooks, identifiers, and Bedrock property synchronization
  are reachable from standalone runtime paths.
- Live client vehicle controllers cover the requested boats, horses, camels,
  happy ghasts, nautilus, and boostable vehicles. Movement, attributes, fluid
  scanning/flow, water entry, climbing, bounce, support blocks, passengers, and
  Java synchronization are wired.
- Piston handling now includes block-event lifecycle, state-keyed behavior,
  sticky attachment BFS, moving-block UpdateBlock/NBT, collision ownership, and
  final block restoration.

Representative commits:

- [`b252477db`](https://github.com/minekube/geyserite/commit/b252477db)
- [`c956573ea`](https://github.com/minekube/geyserite/commit/c956573ea)
- [`f721ecfd1`](https://github.com/minekube/geyserite/commit/f721ecfd1)
- [`20904ea3c`](https://github.com/minekube/geyserite/commit/20904ea3c)

`f721ecfd1` contains both custom-item and custom-entity work because two agents
shared the Git index while committing. No content was lost, but its commit scope
is broader than its subject.

### Custom items, inventory, resource packs, and registries

- Custom Item API v2 types, predicates, JSON readers, lifecycle registration,
  per-palette runtime IDs, data-driven Bedrock components, and live translation.
- Exact MCProtocolLib data-component IDs and decode/skip layouts used by the
  target, including charged/bundle templates and repairable, kinetic, piercing,
  swing, and attack-range components.
- Vanilla default-component merging/removal, override validation, runtime
  predicate evaluation, remapped block/entity placer behavior, and the major
  Bedrock custom-item component conversions.
- Resource-pack negotiation, 256 KiB chunk transfer, queue pacing, option
  mutation, and the mutable SessionLoadResourcePacksEvent core implementation.
- Inventory/enchantment parity work, including option state, action ordering,
  component matching, potent sulfur mapping, and attribute lore.
- Exact built-in sound ordinal mapping, particle event resolution, instruments,
  registry lookup delegation, locale fallback, spectator swing suppression,
  trail particles, and v1001-only attributes.

Representative commits:

- [`b34c76f9b`](https://github.com/minekube/geyserite/commit/b34c76f9b)
- [`babbbd840`](https://github.com/minekube/geyserite/commit/babbbd840)
- [`73fb84985`](https://github.com/minekube/geyserite/commit/73fb84985)
- [`34126e50b`](https://github.com/minekube/geyserite/commit/34126e50b)
- [`e47b43825`](https://github.com/minekube/geyserite/commit/e47b43825)

## Verified integrated state

The combined `main` branch was checked after all agent work completed:

- `cargo check --workspace` passes, with existing warnings.
- `git diff --check` passes.
- `bash e2e/auto-client/converge.sh --mock` succeeds: the Bedrock client fully
  joins, receives 41 packets, and initializes.
- Focused protocol, registry, custom-item, entity, vehicle, piston, resource-pack,
  and API tests passed in their respective commits.

This has **not** yet been verified against a real Paper backend or a real
Xbox-authenticated Bedrock client. The golden-file replay also still needs a
current reference capture before it can establish exact Java Geyser packet
equivalence beyond the mock join flow.

## Analyzer state

The latest generated reports say:

- 724 Java files tracked: 533 ported, 26 marked ready, 165 blocked.
- 122 actionable comments: 25 high, 72 medium, 25 low.
- 9 detected stubs: 0 high, 3 medium, 6 low.

`bun run extract --check` therefore still exits nonzero. The 26 ready entries
include custom-item APIs that are consolidated in Rust and mapping-reader files
whose Java revision differs from the original `fac896ef3` target. For each one:

1. Read the Java source at the checked-out upstream commit.
2. Check whether behavior is already implemented in a consolidated Rust file.
3. If it is implemented, correct analyzer dependency/header recognition.
4. If it is missing, port it completely. Do not hide or rename findings.

Useful reports:

- [`tools/port-analyzer/output/actionable.txt`](tools/port-analyzer/output/actionable.txt)
- [`tools/port-analyzer/output/dependencies.json`](tools/port-analyzer/output/dependencies.json)
- [`tools/port-analyzer/output/stubs.txt`](tools/port-analyzer/output/stubs.txt)

## Prioritized next work

The next upstream range was audited read-only. No Cloudburst or MCProtocolLib
dependency pin change was found for that batch. Implement in this order.

### 1. Registry, collision, damage, and particle parity

- Update the collision resource parser in
  `crates/geyserite-core/src/registry/populator/block.rs`: current Rust reads the
  `collisions` key while the target `CollisionRegistryLoader` reads `shapes`.
  Update the associated mappings/integrated-pack resources and fixtures together.
- Port the damage-cause cache path from `JavaRegistries`, `RegistryCache`, and
  `JavaDamageEventTranslator`. Rust currently emits a hardcoded Bedrock damage
  cause in `translator/protocol/java/damage_event.rs`.
- Port the target particle changes in `level_particles.rs`, including tinted-leaf
  Molang handling and glow/wax/scrape color behavior.

### 2. Invalid inbound packet boundaries

- Represent expected invalid-wire packets distinctly in `bedrock-protocol-rs`.
- Carry that distinction through
  `crates/geyserite-core/src/network/connection_handler.rs` and `handler.rs`.
- Match the target's `InvalidPacketHandler`/`IllegalPacketException` semantics:
  expected invalid client data must not be reported like an internal translator
  failure. Add executable packet/connection tests.

### 3. Firework entities and WorldBorder

- Rust has no equivalent of the target `FireworkEntity`. Add typed firework
  metadata/state, ticking, spawn, and cache integration through `entity/base.rs`,
  `add_entity.rs`, and `set_entity_data.rs`.
- Port the target WorldBorder collision-dimension restoration/zeroing and floored
  boundary behavior in `session/cache/world_border.rs`.

### 4. Built-in mappings and inventory follow-ups

- Port `BuiltInMappings` as a real standalone registry source. This is coupled to
  the updated mappings resource and `GeyserIntegratedPack.mcpack`; do not create a
  parser without shipping the assets and custom block/item lifecycle integration.
- Port the target `AnvilInventoryUpdater` damageability/component-holder changes,
  including excluding the enchantment currently being applied.
- Set the existing Bedrock shaped-recipe `assume_symmetry` field according to the
  target `GeyserShapedRecipe` behavior.
- Re-audit the remaining custom-item registration changes in the new upstream
  range against the now-live v2 registry rather than duplicating it.

### 5. Instantiable Geyser and stronger equivalence tests

`crates/geyserite-core/src/geyser.rs` still owns a global
`OnceCell<Geyser>`. Remove this singleton and make `Geyser` instantiable so tests
can construct isolated core/session state and in-memory connections. The current
constraint is also documented near `network/handler.rs`.

This unlocks:

- A true session-level Custom Item runtime-selection test.
- In-memory login and resource-pack negotiation tests.
- Golden replay without spawning a separate singleton process.
- Parallel tests without shared global state.

### 6. Finish the analyzer honestly

- Re-run `bun install && bun run extract` after the upstream pin/resource update.
- Work through all HIGH actionable items and ready files from the actual pin.
- Fix false positives in `tools/port-analyzer/extract.ts` rather than altering
  truthful source comments.
- Do not advance the declared completed target until
  `bun run extract --check` exits zero.

## Completion checklist for the next session

1. Fetch upstream and use `$geyser-upstream-audit` followed by
   `$geyser-port-batch` if new commits exist.
2. Confirm the exact Java commit before using analyzer results.
3. Port each selected Java batch and all of its dependencies completely.
4. Run focused behavioral tests and `cargo check --workspace`.
5. Run `bash e2e/auto-client/converge.sh --mock` after major protocol/runtime work.
6. Run `bun run extract --check`; fix code or analyzer recognition rather than
   suppressing findings.
7. Commit only source changes and deliberate resource updates; keep incidental
   generated report churn out unless the project explicitly wants snapshots.
8. Add real Paper, Xbox-authenticated client, and refreshed golden replay
   verification before claiming broad production parity.
