# Upstream Source References

This directory contains **read-only Git submodules** pinned to specific commits. These are the original Java/protocol implementations that Geyserite is being ported from.

> ⚠️ **DO NOT MODIFY** files in this directory. They exist solely as reference material.

## Submodules

Each submodule tracks a branch (via `branch = <name>` in `.gitmodules`) but is **pinned to a specific commit**. The pin represents the last upstream commit that has been **verified ported** to Rust.

| Path                           | Branch   | Repository                                                                      | Purpose                                                  |
| ------------------------------ | -------- | ------------------------------------------------------------------------------- | -------------------------------------------------------- |
| `GeyserMC/Geyser`              | `master` | [GeyserMC/Geyser](https://github.com/GeyserMC/Geyser)                           | Main Geyser proxy - the primary source for porting logic |
| `GeyserMC/MCProtocolLib`       | `master` | [GeyserMC/MCProtocolLib](https://github.com/GeyserMC/MCProtocolLib)             | Java Edition protocol implementation                     |
| `GeyserMC/mappings`            | `master` | [GeyserMC/mappings](https://github.com/GeyserMC/mappings)                       | Block/item/entity mappings between Java and Bedrock      |
| `CloudburstMC/Protocol`        | `3.0`    | [CloudburstMC/Protocol](https://github.com/CloudburstMC/Protocol)               | Bedrock Edition protocol implementation                  |
| `RaphiMC/MinecraftAuth`        | `main`   | [RaphiMC/MinecraftAuth](https://github.com/RaphiMC/MinecraftAuth)               | Microsoft/Xbox authentication library                    |
| `Mojang/bedrock-protocol-docs` | `main`   | [Mojang/bedrock-protocol-docs](https://github.com/Mojang/bedrock-protocol-docs) | Official Mojang Bedrock protocol documentation           |

## Usage for Porting

When porting code from Java to Rust:

1. **Find the Java source** in `GeyserMC/Geyser` (main proxy logic)
2. **Reference protocol details** in `MCProtocolLib` (Java) or `CloudburstMC/Protocol` (Bedrock)
3. **Use mappings** from `GeyserMC/mappings` for cross-edition translation
4. **Consult official docs** in `Mojang/bedrock-protocol-docs` for Bedrock packet structures

## External Dependencies (Not Submodules)

Some Geyser dependencies are utility libraries (not critical for porting). Clone if needed:

| Library   | Repository                                                   | Used For        |
| --------- | ------------------------------------------------------------ | --------------- |
| adventure | [kyori/adventure](https://github.com/KyoriPowered/adventure) | Text components |
| math      | [CloudburstMC/math](https://github.com/CloudburstMC/math)    | Math utilities  |

**⚠️ NEVER implement from web specs (wiki.vg, minecraft.wiki).** Always find and read the actual Java library source code that Geyser uses.

```bash
# Check what libraries Geyser depends on
grep -E "group.*name.*version" GeyserMC/Geyser/gradle/libs.versions.toml
```

## Key Directories

### GeyserMC/Geyser

- `core/src/main/java/org/geysermc/geyser/` - Main Geyser implementation
- `core/.../translator/` - Packet translators (Java ↔ Bedrock)
- `core/.../entity/` - Entity handling
- `core/.../session/` - Session management

### CloudburstMC/Protocol

- `bedrock-codec/` - Bedrock packet codec
- `bedrock-connection/` - Bedrock network layer

### Mojang/bedrock-protocol-docs

- `html/` - Protocol documentation as HTML
- `dot/` - GraphViz diagrams of data structures

## Syncing with Upstream (Fetch-Port-Verify-Update Loop)

The submodule pin always represents **what has been ported to Rust**. Never update the pin before completing the port.

### Primary Trigger: GeyserMC/Geyser

**GeyserMC/Geyser is the central repo** - it imports the other Java repos as dependencies:

- `CloudburstMC/Protocol` - Bedrock protocol (dependency in Geyser's `build.gradle.kts`)
- `GeyserMC/MCProtocolLib` - Java protocol (dependency)
- `GeyserMC/mappings` - Translation mappings (loaded at runtime)
- `Mojang/bedrock-protocol-docs` - Reference only (not a Geyser dependency, just documentation)

### Why Geyser-Driven, Not Dependency-Driven?

**DO NOT port dependency updates (Protocol, MCProtocolLib, mappings) independently.**

Even if `CloudburstMC/Protocol` has 50 new commits ahead of our pin, do NOT port them until Geyser actually uses them. Why?

1. **Work-in-progress** - Upstream maintainers may be preparing features Geyser doesn't use yet
2. **Breaking changes** - Protocol changes without corresponding Geyser changes may break the port
3. **Wasted effort** - You might port code that Geyser never adopts or that gets refactored

**The rule:** Geyser's dependency versions define what needs to be ported. The dependency submodules just provide the source code at the version Geyser requires.

### Submodule Pins = Agent Memory (Stateless Design)

The agent has no persistent memory between sessions. **The submodule pins ARE the memory:**

| What agent needs to know      | Where to find it                     |
| ----------------------------- | ------------------------------------ |
| "What have I already ported?" | Current submodule pin (HEAD)         |
| "What does Geyser need?"      | Geyser's `gradle/libs.versions.toml` |
| "What's the gap to port?"     | Diff from pin to required version    |

This is **stateless** - any agent can pick up where another left off just by reading the repo state.

### The Complete Porting Algorithm

**Diff by file, not commit-by-commit.** Early versions of this doc had the agent replay each
unported Geyser commit individually, in order. Don't do that once the gap is more than a
handful of commits: with dozens or hundreds of unported commits, many touch the same file
repeatedly, and intermediate states get superseded (a function added in commit N gets
refactored in N+12, a bug introduced in N+3 gets fixed in N+40). Replaying every commit wastes
effort porting states that never need to exist in Rust. Instead, diff each changed file
between the pin and the target commit to see the **net change**, and port that.

When triggered by new Geyser commits, working in **batches** (see "Batching large gaps" below
for how to size a batch when the gap is large):

```
1. FETCH Geyser upstream (don't checkout)

2. PICK a target commit for this batch: either the latest fetched commit, or - for a large
   gap - the oldest commit that's still a reasonable chunk of work (see batching below).

3. CHECK dependency versions across the whole batch in one diff, not per-commit:
     git diff <pin>..<target> -- gradle/libs.versions.toml build.gradle.kts
   If a dependency's required version moved past what we have pinned, STOP and port that
   dependency gap first (recurse into its own repo with the same file-diff approach), then
   come back to this batch.

4. LIST files changed across the whole batch:
     git diff --name-only <pin>..<target> -- core/src/main/java/org/geysermc/geyser/
   (scope the path to whatever subsystem you're porting - core, a specific translator
   package, etc. - rather than diffing the entire repo at once if the batch is large)

5. For each changed file (group closely-related files together, e.g. a translator and its
   test), get the NET diff and port that final state, not the intermediate history:
     git diff <pin>..<target> -- <file>
   Read the FULL current file at <target> when the diff is hard to follow in isolation -
   the diff shows what changed, but the target file's full content is the ground truth for
   what the Rust port should now match.

6. TEST the Rust implementation (cargo check --workspace, cargo test --workspace, and the
   join-proof regression check - see `$geyser-equivalence-testing` for exact commands)

7. COMMIT Rust changes (reference the upstream commit range ported, not just one SHA)

8. UPDATE the Geyser submodule pin to <target> (or to whatever commit you actually finished
   porting through, if you stopped partway through a large gap - the pin must always equal
   "everything up to and including this commit has been ported", never further)

9. If dependencies were bumped, UPDATE those pins too (all pins that moved land in the same
   commit as the Geyser pin bump they were required for)
```

**Batching large gaps:** when the unported range is large (dozens+ commits), don't try to
consume it in one pass. Pick a batch boundary that's a coherent chunk of work - e.g. "the next
30-50 commits" or "up to the next commit that bumps a dependency version" (dependency bumps
are natural batch boundaries since they force a pause anyway). Land each batch as its own
verified, pin-advancing commit/PR before starting the next. This keeps the stateless
pin-as-memory property intact (any agent, including a fresh one with no session memory, can
resume exactly where the last batch left off) and keeps each PR reviewable instead of one
unreviewable mega-diff for the whole gap.

**`git log --reverse` is not a strict linear sequence - it interleaves parallel feature
branches.** A plain `git log <pin>..origin/master --oneline --reverse` mixes commits from
concurrent feature branches together in topological order, which can look like a flat
sequence but isn't one: a commit near the "start" of that list might actually be on a
side branch that only merges back in much later. Before treating some commit as your batch
target, verify it's actually a descendant of your current pin:

```bash
git merge-base --is-ancestor <pin> <target-commit> && echo "direct ancestor" || echo "NOT direct - on a parallel branch"
```

If it's not a direct ancestor, find where the branches converge (`git merge-base <pin> <target>`)
and check whether that merge-base is itself a merge commit with the feature branch as one parent
(`git show --no-patch --format="%P" <merge-base>` - two parent hashes means yes). If so, treat
the WHOLE feature branch as a single batch boundary - diff net `<pin>..<merge-commit>` as one
unit rather than trying to walk the branch's individual commits one at a time, since those
intermediate commits don't represent states the port needs to pass through individually (this
is the same file-diff-not-commit-replay principle above, just applied at branch granularity).
Use `git log <pin>..<target> --ancestry-path` (not plain `--reverse`) to see only commits on
the true direct line when you need to distinguish "next real step" from "unrelated parallel work
that happens to land in the same flat-chronological window."

### Example: Geyser Bumps Protocol Version

```
Current state:
  - Geyser pin:   @ abc123 (ported)
  - Protocol pin: @ def456 (ported)

New Geyser commit xyz789:
  - Changes gradle/libs.versions.toml
  - Protocol version: 3.0.5 → 3.1.0
  - Uses new Protocol.sendFoo() method

Agent workflow:
  1. Fetch Geyser, see commit xyz789
  2. Detect: Protocol bumped to 3.1.0
  3. Check: Protocol pin def456 is < 3.1.0 tag
  4. STOP Geyser porting
  5. Find Protocol commits from def456..3.1.0
  6. Port those Protocol changes to Rust first
  7. Return to Geyser commit xyz789
  8. Port it (now Protocol.sendFoo() exists in Rust)
  9. Commit: bump both Geyser AND Protocol pins together
```

### Detecting Dependency Version Requirements

```bash
# Check if Geyser's dependency versions changed
cd upstream/GeyserMC/Geyser
git fetch origin
git diff HEAD..origin/master -- gradle/libs.versions.toml build.gradle.kts
```

If dependency versions changed, identify which upstream repo is affected and port it first.

### Quick Status Check

```bash
# Fetch all upstreams and see how far behind each submodule is
cd /path/to/geyserite
for dir in upstream/*/*; do
  [ -d "$dir/.git" ] || continue
  SUBMODULE_PATH=$(echo "$dir" | sed 's|^\./||')
  BRANCH=$(git config -f .gitmodules submodule."$SUBMODULE_PATH".branch)
  echo "=== $dir (tracking $BRANCH) ==="
  (cd "$dir" && git fetch origin 2>/dev/null && \
   echo "$(git rev-list --count HEAD..origin/$BRANCH 2>/dev/null || echo 0) commits behind")
done
```

Or check a single submodule:

```bash
# Set the submodule you want to check (examples below)
#   SUBMODULE=upstream/GeyserMC/Geyser
#   SUBMODULE=upstream/CloudburstMC/Protocol
#   SUBMODULE=upstream/Mojang/bedrock-protocol-docs
SUBMODULE=upstream/<Org>/<Repo>

cd $SUBMODULE
git fetch origin

# Get the tracked branch from .gitmodules (e.g., master, 3.0, main)
BRANCH=$(git config -f "$(git rev-parse --show-toplevel)/.gitmodules" submodule."$SUBMODULE".branch)

git log HEAD..origin/$BRANCH --oneline    # Commits not yet ported
git diff --stat HEAD..origin/$BRANCH      # Files changed (your "to-do list")
```

### Step 1: Fetch (DO NOT checkout)

```bash
# Pick the submodule to sync
SUBMODULE=upstream/<Org>/<Repo>

cd $SUBMODULE
git fetch origin

# Get tracked branch (each submodule may track a different branch)
BRANCH=$(git config -f "$(git rev-parse --show-toplevel)/.gitmodules" submodule."$SUBMODULE".branch)

# See unported commits
git log HEAD..origin/$BRANCH --oneline

# See what changed in specific files
git diff HEAD..origin/$BRANCH -- path/to/file.java
```

> **Why fetch, not pull?** Fetch downloads commits without changing your working directory.
> This lets you compare old vs new Java code side-by-side while porting.

### Step 2: Port to Rust

While the submodule remains at the old commit:

1. **Read the diff** - understand what changed in Java
2. **Implement in Rust** - make equivalent changes in `crates/`
3. **Test** - run `cargo test` and integration tests
4. **Commit Rust changes** - with message referencing the upstream commit

```bash
# Example: porting commit abc123 from an upstream repo
git commit -m "port: implement X from <Org>/<Repo>@abc123

Ported from upstream commit abc123:
- Added foo handling
- Fixed bar edge case
"
```

### Step 3: Update Pin (Only After Verified Port)

Once Rust port is complete and tests pass:

```bash
SUBMODULE=upstream/<Org>/<Repo>

cd $SUBMODULE
git checkout <ported-commit-sha>   # Move to the commit you just ported
cd "$(git rev-parse --show-toplevel)"
git add $SUBMODULE
git commit -m "upstream: bump <Org>/<Repo> to <short-sha>

Ported changes:
- <list what was ported>
"
```

### Why This Workflow?

| Principle           | Benefit                                                             |
| ------------------- | ------------------------------------------------------------------- |
| **Pin = Ported**    | The submodule commit is proof of what's been ported                 |
| **Diff = To-Do**    | `git diff HEAD..origin/$BRANCH` shows remaining work                |
| **Fetch, not Pull** | Compare old/new Java side-by-side during porting                    |
| **Branch tracking** | `git submodule update --remote` available when ready to pull latest |

### Checking Port Debt

To see how many commits behind your Rust port is:

```bash
SUBMODULE=upstream/<Org>/<Repo>

cd $SUBMODULE
git fetch origin
BRANCH=$(git config -f "$(git rev-parse --show-toplevel)/.gitmodules" submodule."$SUBMODULE".branch)
git rev-list --count HEAD..origin/$BRANCH
# Output: 42  (meaning 42 commits need porting)
```
