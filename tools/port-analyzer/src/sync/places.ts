/**
 * Where the port of a Java class most likely is, if no Rust file names it
 */

/** Name of a type -> the files that declare it. Macros declare types in the same form. */
export function readTypes(rust: Map<string, string>): Map<string, string[]> {
  const types = new Map<string, string[]>();
  for (const [path, source] of rust) {
    for (const name of new Set([...source.matchAll(/^\s*(?:pub(?:\([^)]*\))?\s+)?(?:struct|enum|trait|type|union)\s+(\w+)/gm)].map((it) => it[1]!))) {
      types.set(name, [...(types.get(name) ?? []), path]);
    }
  }
  return types;
}

/** `BookEditSerializer_v924` writes the `BookEditPacket`, which has its codec with it in Rust */
export function possibleNames(javaClass: string): string[] {
  const packet = /^(\w+?)Serializer(?:_v\w+)?$/.exec(javaClass)?.[1];
  return packet ? [javaClass, `${packet}Packet`, packet] : [javaClass];
}

export function findPlaces(javaClass: string, types: Map<string, string[]>, crate = ""): string[] {
  for (const name of possibleNames(javaClass)) {
    const files = types.get(name)?.filter((it) => it.startsWith(crate));
    if (files?.length) return files;
  }
  return [];
}
