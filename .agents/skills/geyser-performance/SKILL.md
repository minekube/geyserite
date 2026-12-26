---
name: geyser-performance
description: Measure and reduce the memory, processor time and latency of Geyserite, or judge a claim about them. Use for profiling, benchmarks, memory limits of containers, slow ticks, many players, and before changing how something is stored, shared, queued or compressed.
---

# Geyser performance

Make Geyserite smaller or faster without changing what a player gets, and prove both.

## Required context

Read `../../../AGENTS.md` and [how to measure](references/measuring.md). Before you try an idea, look into
[what was tried](references/tried.md): it says what is in, what was refused, and why.

## The rules

1. **Measure first.** Take the largest line of a profile of the real program, not what looks wasteful in the code. Say for each
   number if it is measured, calculated or estimated. Calculated numbers were often wrong by a factor of 2.
2. **The behavior stays that of Java.** The same packets in the same order. If something can't stay, it needs a decision and not
   a commit. The oracle and `--test compare` show it.
3. **Nobody has to leave to save memory,** and everybody can always join. What a player can cost is limited where it waits,
   so the server that sends has to wait.
4. **Everything that waits has a limit in bytes**, for one player and for all together. See the traps in
   [porting lessons](../geyser-port-batch/references/porting-lessons.md).
5. **Look at the peaks, too:** everybody joins, changes the dimension or crosses a chunk border at once. 100 players
   who walk needed 38 MB, and up to 65 MB more when all changed the dimension at once (December 2026, made up chunks).
6. **One change, one number.** Compare the commit before and after with the same settings, and write both hashes down.
7. **Undo what brings nothing.** Faster code that is harder to read has to earn it.

## Work

1. Profile, and name the owner of the largest part.
2. Look for it in `references/tried.md` and on the open branches.
3. Change it, with a test for what stays the same, and one for the limit if there is one.
4. Measure before and after, in turns.
5. Add a line to `references/tried.md`, also if it failed. That line saves the next one a day.

## Report

Both commits, the machine, how it was built, the scene, how many runs, the table with before and after, what got worse, and
what was not measured.
