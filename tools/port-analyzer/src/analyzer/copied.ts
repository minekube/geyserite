/**
 * Libraries of others that are copied into this repository
 *
 * `data/copied.json` names each of them with its source, version and licence, and says what its original files
 * are. What the original says or does isn't our debt. What we have changed in it is, like all of our code.
 */

import { join } from "path";
import { findMacroCalls } from "../scanner/macro-scanner.js";
import { findActionableComments } from "../scanner/comment-scanner.js";
import { findStubFunctions } from "../scanner/stub-scanner.js";
import { findUnderscoreArgs } from "../scanner/underscore-scanner.js";
import { blobId } from "../sync/resources.js";

export type FindingKind = "comment" | "function" | "parameter" | "macro";

export interface OriginalFile {
  /** The id that git gives its content */
  id: string;
  /** What the scanners find in it, as `kind: text`, once for each time */
  findings?: string[];
}

export interface CopiedLibrary {
  /** The directory, from the root of the repository */
  path: string;
  name: string;
  version: string;
  source: string;
  /** The commit of the source that is this version */
  commit: string;
  licence: string;
  /** Path in the directory -> the file as its authors wrote it */
  files: Record<string, OriginalFile>;
}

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

export const COPIED = join(import.meta.dir, "../../data/copied.json");
export const readCopied = async () => (await Bun.file(COPIED).json()) as CopiedLibrary[];
