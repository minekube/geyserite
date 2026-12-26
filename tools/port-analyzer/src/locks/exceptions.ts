/** What the check for locks finds although it can't happen, and why */

import type { Nesting, Step } from "./nesting.js";

export interface Exception {
  /** Functions on the way from the one that has a lock to where another one is taken, in this order */
  way: string[];
  /** Only while this lock is held. Without it nothing ever goes this way. */
  held?: string;
  /** Only if this lock is taken at the end */
  taken?: string;
  reason: string;
}

const HEADS = "the entity of a head is not known to the server, so nobody rides on it";

export const EXCEPTIONS: Exception[] = [
  { way: ["PlayerClass::despawn", "spawn_parrot"], reason: "a player who disappears only loses their parrots" },
  {
    way: ["InventoryHolder::inherit_from", "InventoryHolder::inventory_mut"],
    reason: "a new inventory gets what the open one has, so these are two",
  },
  { way: ["SkullCache::free_entity", "remove_passengers"], reason: HEADS },
  { way: ["SkullCache::clear", "remove_passengers"], reason: HEADS },
  {
    way: [],
    held: "GeyserSession.downstream",
    taken: "DownstreamSession.state",
    reason: "`downstream` is only written once, before there is a connection. If a session ever gets a second one, "
      + "`send_to_server` and `send_command_packet` have to clone it first, as `java_state` does",
  },
];

/** Functions with a call that looks like taking a lock, but doesn't take one of ours */
export const OTHER_LOCKS = [
  {
    file: "bedrock-protocol-rs/src/network/external_signaling/state_store.rs",
    id: "StateStore::open",
    reason: "locks a file, and doesn't wait for it",
  },
  { file: "geyserite-standalone/src/console.rs", id: "start", reason: "the input of the console, which only one thread reads" },
];

export function isOtherLock({ id, place }: Step): boolean {
  return OTHER_LOCKS.some((it) => it.id === id && place.startsWith(`${it.file}:`));
}

export class Exceptions {
  private readonly unused: Set<Exception>;

  constructor(private readonly exceptions: Exception[]) {
    this.unused = new Set(exceptions);
  }

  /** If no call goes this way, whatever is held */
  isImpossible(path: Step[]): boolean {
    return this.find((it) => !it.held && !it.taken && goesAlong(path, it.way));
  }

  explain({ held, taken, path }: Nesting): boolean {
    return this.find((it) =>
      (it.held ?? held.name) === held.name && (it.taken ?? taken.name) === taken.name && goesAlong(path, it.way)
    );
  }

  /** The ones that explain nothing anymore */
  findUnused(): Exception[] {
    return [...this.unused];
  }

  private find(matches: (it: Exception) => boolean): boolean {
    const found = this.exceptions.find(matches);
    if (found) this.unused.delete(found);
    return found !== undefined;
  }
}

function goesAlong(path: Step[], way: string[]): boolean {
  let next = 0;
  for (const { id } of path) if (id === way[next]) next++;
  return next === way.length;
}
