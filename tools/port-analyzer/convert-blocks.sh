#!/bin/bash
# Extract and convert block definitions from Java to Rust

JAVA_FILE="../../upstream/GeyserMC/Geyser/core/src/main/java/org/geysermc/geyser/level/block/Blocks.java"

# Extract block definitions (lines starting with block declarations)
grep -A 20 "^\s*public static final Block [A-Z_]* = register" "$JAVA_FILE" |
  # Join multi-line definitions  
  sed ':a;N;$!ba;s/\n\s*\./ ./g' |
  # Convert Java syntax to Rust
  sed -E 's/public static final Block ([A-Z_]+) = register\(new ([A-Za-z]+)\("([^"]+)", /pub static ref \1: \2 = \2::new("\3", /' |
  # Convert builder() to BlockBuilder::new()
  sed 's/builder()/BlockBuilder::new()/' |
  # Add semicolons
  sed 's/));$/);/' |
  # Convert method names to snake_case
  sed -E 's/\.requiresCorrectToolForDrops\(\)/.requires_correct_tool_for_drops()/' |
  sed -E 's/\.destroyTime\(([^)]+)\)/.destroy_time(\1)/' |
  sed -E 's/\.pushReaction\(([^)]+)\)/.push_reaction(\1)/' |
  sed -E 's/\.setBlockEntity\(([^)]+)\)/.set_block_entity(\1)/' |
  sed -E 's/\.booleanState\(([^)]+)\)/.boolean_state(\1)/' |
  sed -E 's/\.intState\(([^)]+)\)/.int_state(\1)/' |
  sed -E 's/\.enumState\(([^)]+)\)/.enum_state(\1)/'

