#!/usr/bin/env bun
/**
 * Packet diff CLI
 *
 * Compare two packet capture timelines and find divergences
 */

import { program } from "commander";
import chalk from "chalk";
import { readFileSync, writeFileSync } from "fs";
import { compareTimelines } from "./diff.js";
import { DEFAULT_NORMALIZATION } from "./normalize.js";
import type { PacketEntry } from "./types.js";
import { generateHTMLReport } from "./html.js";

program
  .name("packet-diff")
  .description("Compare packet capture timelines to find divergences")
  .version("0.1.0");

program
  .command("compare")
  .description("Compare two packet capture files")
  .argument("<file1>", "First capture file (JSONL)")
  .argument("<file2>", "Second capture file (JSONL)")
  .option("-o, --output <file>", "Output HTML report to file")
  .option("--no-normalize", "Disable normalization (compare raw timestamps)")
  .action((file1: string, file2: string, options: any) => {
    try {
      console.log(chalk.blue("Loading packet captures..."));

      // Load both files
      const packets1 = loadJSONL(file1);
      const packets2 = loadJSONL(file2);

      console.log(chalk.green(`  File 1: ${packets1.length} packets`));
      console.log(chalk.green(`  File 2: ${packets2.length} packets`));
      console.log();

      // Compare
      console.log(chalk.blue("Comparing timelines..."));
      const config = options.normalize ? DEFAULT_NORMALIZATION : { rules: [], ignoreFields: [] };
      const result = compareTimelines(packets1, packets2, config);

      // Print summary
      console.log(chalk.bold("\n=== COMPARISON RESULT ===\n"));

      if (result.divergenceIndex === null) {
        console.log(chalk.green("✓ Timelines match perfectly!"));
        console.log(chalk.green(`  All ${result.summary.matchingPackets} packets identical`));
      } else {
        console.log(chalk.red(`✗ Divergence found at packet #${result.divergenceIndex}`));
        console.log(chalk.yellow(`  Matching packets: ${result.summary.matchingPackets}`));
        console.log(chalk.yellow(`  Total differences: ${result.differences.length}`));
        console.log();

        // Show first divergence
        if (result.summary.firstDivergence) {
          const div = result.summary.firstDivergence;
          console.log(chalk.bold(`First divergence at packet #${div.index}:`));
          console.log();

          console.log(chalk.cyan("  File 1:"));
          printPacket(div.packet1, "    ");
          console.log();

          console.log(chalk.cyan("  File 2:"));
          printPacket(div.packet2, "    ");
          console.log();

          console.log(chalk.red("  Differences:"));
          for (const diff of div.differences) {
            console.log(chalk.red(`    ${diff.field}:`));
            console.log(chalk.gray(`      File 1: ${JSON.stringify(diff.value1)}`));
            console.log(chalk.gray(`      File 2: ${JSON.stringify(diff.value2)}`));
          }
        }

        // Show summary of all differences
        console.log();
        console.log(chalk.bold("All differences:"));
        const byType = {
          missing: result.differences.filter((d) => d.type === "missing").length,
          extra: result.differences.filter((d) => d.type === "extra").length,
          mismatch: result.differences.filter((d) => d.type === "mismatch").length,
        };
        console.log(chalk.yellow(`  Missing in file 2: ${byType.missing}`));
        console.log(chalk.yellow(`  Extra in file 2: ${byType.extra}`));
        console.log(chalk.yellow(`  Mismatched: ${byType.mismatch}`));
      }

      // Generate HTML report
      if (options.output) {
        console.log();
        console.log(chalk.blue(`Generating HTML report...`));
        const html = generateHTMLReport(result, packets1, packets2);
        writeFileSync(options.output, html);
        console.log(chalk.green(`✓ Report saved to ${options.output}`));
      }

    } catch (error) {
      console.error(chalk.red("Error:"), error);
      process.exit(1);
    }
  });

program.parse();

/**
 * Load JSONL file (one JSON object per line)
 */
function loadJSONL(filepath: string): PacketEntry[] {
  const content = readFileSync(filepath, "utf-8");
  const lines = content.trim().split("\n");
  return lines.map((line, i) => {
    try {
      return JSON.parse(line);
    } catch (e) {
      throw new Error(`Failed to parse line ${i + 1} in ${filepath}: ${e}`);
    }
  });
}

/**
 * Print packet details
 */
function printPacket(packet: PacketEntry, indent: string = "") {
  console.log(`${indent}${chalk.bold(packet.name)} (ID ${packet.id})`);
  console.log(`${indent}Direction: ${packet.dir}, Protocol: ${packet.proto}`);
  console.log(`${indent}State: ${packet.state}, Size: ${packet.size} bytes`);
  console.log(`${indent}Timestamp: ${(packet.ts / 1000).toFixed(2)}ms`);
}
