/**
 * Libraries of others that are copied into this repository
 *
 * `data/copied.json` names each of them with its source, version and licence, and says what its original files
 * are. What the original says or does isn't our debt. What we have changed in it is, like all of our code.
 */

import { Schema } from "effect";
import { readData, writeData } from "../data.js";
import { findMacroCalls } from "../scanner/macro-scanner.js";
import { findActionableComments } from "../scanner/comment-scanner.js";
import { findStubFunctions } from "../scanner/stub-scanner.js";
import { findUnderscoreArgs } from "../scanner/underscore-scanner.js";
import { blobId } from "../sync/resources.js";

export type FindingKind = "comment" | "function" | "parameter" | "macro";

const OriginalFile = Schema.Struct({
  /** The id that git gives its content */
  id: Schema.String,
  /** What the scanners find in it, as `kind: text`, once for each time */
  findings: Schema.optionalKey(Schema.Array(Schema.String)),
});
export type OriginalFile = typeof OriginalFile.Type;

const CopiedLibrary = Schema.Struct({
  /** The directory, from the root of the repository */
  path: Schema.String,
  name: Schema.String,
  version: Schema.String,
  source: Schema.String,
  /** The commit of the source that is this version */
  commit: Schema.String,
  licence: Schema.String,
  /** Path in the directory -> the file as its authors wrote it */
  files: Schema.mutableKey(Schema.Record(Schema.String, OriginalFile)),
});
export type CopiedLibrary = typeof CopiedLibrary.Type;

const idOf = (content: string) => blobId(new TextEncoder().encode(content));
const keyOf = (kind: FindingKind, text: string) => `${kind}: ${text}`;

export function describeOriginal(content: string): OriginalFile {
  const findings = [
    ...findActionableComments(content, "").map((it) => keyOf("comment", it.content)),
    ...findStubFunctions(content, "").map((it) => keyOf("function", it.name)),
    ...findUnderscoreArgs(content, "").map((it) => keyOf("parameter", it.content)),
    ...findMacroCalls(content, "").map((it) => keyOf("macro", `${it.macro} ${it.message}`)),
  ];
  return { id: idOf(content), ...(findings.length > 0 ? { findings } : {}) };
}

/** A file in the directory of a copied library */
export interface CopiedFile {
  /** Null for a file that we have added */
  original: OriginalFile | null;
  isUnchanged: boolean;
  /** Whether a finding is of us. Each finding of the original is taken only once. */
  isOurs(kind: FindingKind, text: string): boolean;
}

/** Null if the file is in no copied library */
export function findCopied(libraries: CopiedLibrary[], file: string, content: string): CopiedFile | null {
  const library = libraries.find((it) => file.startsWith(it.path));
  if (!library) return null;
  const original = library.files[file.slice(library.path.length)] ?? null;
  const known = [...(original?.findings ?? [])];
  return {
    original,
    isUnchanged: original?.id === idOf(content),
    isOurs(kind, text) {
      const at = known.indexOf(keyOf(kind, text));
      if (at >= 0) known.splice(at, 1);
      return at < 0;
    },
  };
}

const COPIED = "copied.json";
export const readCopied = readData(COPIED, Schema.mutable(Schema.Array(CopiedLibrary)));
export const writeCopied = (libraries: CopiedLibrary[]) => writeData(COPIED, libraries);
