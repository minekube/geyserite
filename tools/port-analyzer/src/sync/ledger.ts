/**
 * Which changed Java files are ported while the pin is still at an older commit
 *
 * `data/ported.json` has the id of the content that was ported for each file. If the file changes again,
 * the id no longer fits and the file is open again. When the pin moves, the entries have done their work.
 */

import { join } from "path";
import { Effect } from "effect";

/** Upstream -> path -> id of the ported content, `gone` for a file that upstream has deleted */
export type Ledger = Record<string, Record<string, string>>;

export const LEDGER = join(import.meta.dir, "../../data/ported.json");
export const GONE = "gone";

export const readLedger = Effect.promise(async (): Promise<Ledger> => {
  const file = Bun.file(LEDGER);
  return (await file.exists()) ? await file.json() : {};
});

const sorted = <T>(it: Record<string, T>) => Object.fromEntries(Object.entries(it).sort(([a], [b]) => (a < b ? -1 : 1)));

export const writeLedger = (ledger: Ledger) =>
  Effect.promise(async () => void (await Bun.write(LEDGER, `${JSON.stringify(sorted(Object.fromEntries(
    Object.entries(ledger).filter(([, files]) => Object.keys(files).length > 0).map(([name, files]) => [name, sorted(files)]),
  )), null, 1)}\n`)));
