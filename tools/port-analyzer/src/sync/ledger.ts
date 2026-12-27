/**
 * Which changed Java files are ported while the pin is still at an older commit
 *
 * `data/ported.json` has the id of the content that was ported for each file. If the file changes again,
 * the id no longer fits and the file is open again. When the pin moves, the entries have done their work.
 */

import { Effect, Schema } from "effect";
import { readData, writeData } from "../data.js";

/**
 * The id of the ported content, `gone` for a file that upstream has deleted.
 * If no Rust file names the Java file, `because` says why that is right.
 * `compared` says who has read the whole file against Rust. Names that Rust doesn't mention are hints for that reading.
 */
const EntrySchema = Schema.Union([
  Schema.String,
  Schema.Struct({ content: Schema.String, because: Schema.optionalKey(Schema.NonEmptyString), compared: Schema.optionalKey(Schema.NonEmptyString) }),
]);
export type Entry = typeof EntrySchema.Type;

/** Upstream -> path */
export type Ledger = Record<string, Record<string, Entry>>;
const LedgerSchema = Schema.Record(Schema.String, Schema.Record(Schema.String, EntrySchema));

export const contentOf = (entry: Entry | undefined) => (typeof entry === "object" ? entry.content : entry);
export const reasonOf = (entry: Entry | undefined) => (typeof entry === "object" ? entry.because : undefined);
export const comparedBy = (entry: Entry | undefined) => (typeof entry === "object" ? entry.compared : undefined);

const LEDGER = "ported.json";
export const GONE = "gone";

export const readLedger = Effect.map(readData(LEDGER, LedgerSchema, { absent: {} }), (it) => it as Ledger);

const sorted = <T>(it: Record<string, T>) => Object.fromEntries(Object.entries(it).sort(([a], [b]) => (a < b ? -1 : 1)));

export const writeLedger = (ledger: Ledger) =>
  writeData(LEDGER, sorted(Object.fromEntries(
    Object.entries(ledger).filter(([, files]) => Object.keys(files).length > 0).map(([name, files]) => [name, sorted(files)]),
  )));
