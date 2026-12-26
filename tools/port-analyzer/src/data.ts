/**
 * Reads and writes the notes in `data/`. A name that is written wrong is refused, as it would change what a note is about.
 */

import { join } from "path";
import { Data, Effect, Schema } from "effect";

const FOLDER = join(import.meta.dir, "../data");

export class DataError extends Data.TaggedError("DataError")<{ message: string }> {}

/** `input` is JSON, `name` only says in errors where it is from */
export const decode = <T>(name: string, schema: Schema.ConstraintDecoder<T>, input: string): Effect.Effect<T, DataError> =>
  Effect.try({ try: () => JSON.parse(input) as unknown, catch: (error) => new DataError({ message: `data/${name}: ${(error as Error).message}` }) }).pipe(
    Effect.flatMap((it) => Schema.decodeUnknownEffect(schema)(it, { onExcessProperty: "error" })),
    Effect.mapError((error) => (error instanceof DataError ? error : new DataError({ message: `data/${name}: ${error.message}` }))),
  );

/** `absent` is what a file that isn't there stands for */
export const readData = <T, A = never>(name: string, schema: Schema.ConstraintDecoder<T>, fallback?: { absent: A }): Effect.Effect<T | A, DataError> =>
  Effect.gen(function* () {
    const file = Bun.file(join(FOLDER, name));
    if (yield* Effect.promise(() => file.exists())) return yield* decode(name, schema, yield* Effect.promise(() => file.text()));
    return fallback ? fallback.absent : yield* new DataError({ message: `data/${name} is missing` });
  });

export const writeData = (name: string, data: unknown) =>
  Effect.promise(async () => void (await Bun.write(join(FOLDER, name), `${JSON.stringify(data, null, 1)}\n`)));
