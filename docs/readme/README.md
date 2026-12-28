# The README's pictures and numbers

Nobody writes a number into the README by hand. `build.ts` takes them from the files of [`benchmarks/results`](../../benchmarks/README.md#the-format-of-the-results)
and draws every picture:

```bash
cd docs/readme
bun install
bun run build             # after new results, or a change here
bun run check             # fails if the README or a picture is out of date
bun run build --port      # also counts the Java files again, after `bun run extract` in tools/port-analyzer
```

| File in `benchmarks/results` | What it becomes |
| --- | --- |
| `<date>-<machine>.json` | Both charts and the table. The newest one with `"status": "final"` counts |
| `<date>-<machine>-heavy.json` | A table of the heavy scene, if it belongs to that file |
| `<date>-<machine>-scenes.json` | How many of the player scenes each proxy passes, the newest one that is final |

Without such a file the README says that there are no numbers yet. `geyserlite` may be missing in a file, and the README says so then. The other three
have to be there, or the build stops. It also stops if a number has too few runs.

**To try results that are not final**, name them and a folder. It gets a copy of the README with its pictures, and the real one stays as it is:

```bash
bun run build --results trial.json --scenes trial-scenes.json --out /tmp/readme
```

## The scenes

They are those of `cargo test -p geyserite-test-harness --test live`, see [e2e/README.md](../../e2e/README.md#whole-sessions-on-a-real-server). The file is written after a
run with each proxy, `why` is one sentence for a reader, and only a failure with the verdict `proxy` counts, see [the scenarios](../../benchmarks/README.md#the-scenarios):

```json
{
  "schema": 1, "status": "final", "date": "2027-01-31", "command": "cargo test -p geyserite-test-harness --test live", "harness": "<commit>", "total": 0,
  "systems": [
    { "id": "geyserite", "version": "<version>", "failed": [] },
    { "id": "geyserlite", "version": "<version>", "failed": [{ "name": "looks::everything", "why": "<what went wrong>", "verdict": "proxy" }] }
  ]
}
```
