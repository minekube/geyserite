/**
 * How many mistakes the comparison of texts finds, as `bun run parity --measure` has counted it the last time
 */

import { Schema } from "effect";
import { readData, writeData } from "../data.js";

const FILE = "measured.json";

const MeasuredSchema = Schema.Struct({
  date: Schema.String,
  count: Schema.Number,
  /** Shares of the mistakes in functions of a Java method that are found, from 0 to 1 */
  compared: Schema.Number,
  changed: Schema.Number,
});
export type Measured = typeof MeasuredSchema.Type;

export const readMeasured = readData(FILE, MeasuredSchema, { absent: null });
export const writeMeasured = (it: Measured) => writeData(FILE, it);
