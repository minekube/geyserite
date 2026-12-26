---
name: geyser-teamwork
description: Organize or take part in work of several agents or people on Geyserite at the same time - splitting areas, branches and worktrees, reviews, merging, frozen states, shared machines. Use when you coordinate, integrate, review, or work next to others. Not for a single task that one agent does alone.
---

# Working with many on Geyserite

Several agents only help if nobody waits, nothing gets lost and somebody else checks. Start others only if the user wants
that. Most rules have a case that made them one.

## Roles

- **One integrator** merges, and nobody else pushes to the common state. The worst deadlock so far came in with a merge that an
  author had made on the side.
- **One owner per area.** Split by files, and name the files that everybody needs (`session.rs`, `item_translator.rs`) with the
  one who may change them. Large refactoring goes before or after the others, not beside them.
- **One user for each thing that is there once:** the real client, the calm machine for measuring, the runner.
- **The coordinator** doesn't code. Who does both answers late, and everybody waits.

## A brief that works

The goal, the base as a **commit**, the files that belong to it and those that don't, what others do, how to prove it, and what
to report. The base has to be complete: one was not, because a rule of `.gitignore` had hidden five new files.
Read `git status` after you add files in a new folder.

## Branch and worktree

- Your own worktree, a branch `agent/<area>`, small commits. Never edit in the folder of somebody else.
- No `git stash`: the list is the same for all worktrees, and `pop` takes the work of another one.
- Build and test before the commit. If you didn't, write "not compiled" in the message. The integrator plans with it.
- Before you say you are done, merge the newest common state into your branch, and test that.

## Frozen states

A merged state gets a name of its own that never moves, such as `int/<name>` with a number that counts up. Tests, reviews and measurements
name its commit. When it is green on Linux, the common base moves there. **Green means that the tests ran:** once a state
was "checked" while the live, hostile, network and memory tests were not even compiled, as they have `test = false`.

## Merging

Git only sees lines. The errors are where it shows no conflict:

- **Two arms of a `match`.** Two branches both added one for `SetEntityLinkPacket`. The merge had both, only the first ever ran, and every
  scenario with a vehicle failed. Search for packets that are handled twice.
- **A limit around old code.** One branch put a budget around a loop, another one added a second loop. The new one had none.
- **A line that neither side had.** The deadlock with "already logged in" was written while a conflict was solved. Read each
  conflict with `git show --remerge-diff <merge>`. New lines there need the same review as a commit.
- **Moved files.** A change to the old README was lost, as the other branch had moved that text to another file. If one side
  deletes or moves a file, look for what the other did to it since.
- **Generated files** are made again from the merged state, never taken from one side: tables, stored answers, lists.
- **Tests that were right alone** can fail together, since tables are shared. That is a bug of the test, solve it there.

Write the traps of the next merges down where the integrator reads them, at the time you see them.

**Look for lost work** before you delete branches or call something complete. `git cherry <state> <branch>` lists what
is not in, then compare the lines, as commits that were merged by hand show up as well. One such search found a lost fix
and 5,000 lines of scenarios that were only on their own branches.

## Review

- **Somebody else reviews each branch,** with the Java source next to it, best before the merge. Authors had tests for what they
  had thought of. Reviewers found the login that a limit ended and the comparison that compared nothing.
- **A finding has** an id, a severity, both places, an input, what happens and what should happen, and whether it was run or only read.
  "Might" is none.
- **The author checks it against Java,** fixes it with a test or answers with a reason. The same reviewer looks at the fix.
- **Reviewers can be wrong:** the wrong revision, an old state, a gap that Java has, too. Correct it in the same place.

## A machine that others use

- **One build at a time for each agent,** two jobs, `nice -n 19`, only the crates you changed. Once 20 builds waited for 5 places, and
  nobody got anything done. Collect several fixes before you compile, and only the integrator runs `--workspace`.
- **Disk:** a `target` has 1 to 8 GB. Use `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`, keep debug or release and not both, and delete
  your own when you are done. Once the build folders had 120 GB and the disk 27 left. Never delete the folders of others.
- **End processes by their id** (`echo $!` at the start), never with `pkill` or `killall`. On macOS, options after the pattern are
  further patterns, and one such call ended almost everything the user had open.
- **Containers** need `--cpus 2`, a name and ports of your own. Remove them at the end.
- A measurement next to a build is worth nothing, say when you need the machine for yourself.

## Reports

Commits, what players notice, each test with its result, what was only read, what is open, and which conflicts to expect.
Findings and gaps go into a file that everybody reads, not only into a message. Report on what you found out, not on how.
