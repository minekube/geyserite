/** Finds the locks that a function takes, itself or through the functions it calls, while it has another one */

import type { Exceptions } from "./exceptions.js";
import { readLife, readLock, type Life, type Lock } from "./guards.js";
import { Scope, withoutGuards } from "./inference.js";
import { getOrInsert, headOf, type Fn, type Program } from "./program.js";
import { argumentsOf, calledBy, calledName, descendantsOf, lastName, readMethodCall, type Node } from "./syntax.js";

export interface Nesting {
  held: Lock;
  heldAt: string;
  taken: Lock;
  /** From the function that has the lock to where the other one is taken */
  path: Step[];
}

export interface Step {
  /** The function, such as `GeyserSession::disconnect` */
  id: string;
  place: string;
}

/** Functions that run a closure later, in another task or after the caller has gone on */
const RUNS_LATER =
  /^(?:ensure_in_event_loop|(?:schedule|execute|execute_packet)_in_event_loop|spawn(?:_blocking|_blocking_with|_local)?|defer)$/;

const STANDARD_TYPE = /^(?:Option|Result|Vec|HashMap|HashSet|VecDeque|BTreeMap|String|str|[ui]\d+|[ui]size|f\d+|bool|Instant|Duration|Atomic\w+)$/;

/** How many types may have a method for a call on a value of unknown type to mean all of them */
const MAX_GUESSES = 2;

/** Methods of the standard library and others. A value of unknown type isn't one of ours because it has them. */
const COMMON_METHODS = new Set(
  `abs action add all and_then any append apply as_bytes as_index as_millis as_slice as_str body build bytes ceil chars
   checked_add chunks clear clone close cloned cmp collect concat contains contains_key context copied cos count data decode
   dedup default deserialize drain drop elapsed encode end entry eq error exists exp extend extend_from_slice file_name
   fill filter filter_map find find_map finish first flat_map flatten floor flush fmt fold for_each freeze from get
   get_mut get_or_insert_with handle hash id index init insert into is_closed is_empty is_none_or is_some_and iter iter_mut
   join key keys kind last len level lines load lock log map map_err map_or map_or_else mask matches max message metadata
   min mode name new next notify nth ok_or_else or_insert or_insert_with parse partition path poll pop position pow
   properties property push put_slice put_u8 read read_to_end recv remove replace reserve reset resize retain rev round
   run saturating_sub seek send serialize set set_position shutdown sin size skip_while sort sort_by source split sqrt
   start state status step_by store success sum swap take take_while target text then then_some to_lowercase to_string
   to_vec translate trim truncate update url value values wait windows with with_context write write_all zip`.split(/\s+/),
);

interface Action {
  node: Node;
  /** The closure or async block that runs it later, or on another thread */
  later: number | undefined;
}

interface Call extends Action {
  targets: Fn[];
}

interface LockCall extends Action {
  lock: Lock;
}

interface Guard extends LockCall {
  life: Life;
}

/** A function, with what happens in it */
interface Body {
  fn: Fn;
  body: Node;
  locks: LockCall[];
  guards: Guard[];
  calls: Call[];
  /** Where it calls closures that it was given */
  parameterCalls: { node: Node; name: string }[];
}

/** A closure that runs while the function it is given to has a lock */
interface ClosureLock {
  parameter: string;
  lock: Lock;
  at: string;
}

interface Way {
  lock: Lock;
  path: Step[];
}

export function findNestings(program: Program, exceptions: Exceptions): Nesting[] {
  const bodies = new Map<Fn, Body>();
  for (const fn of program.functions) {
    if (fn.body) bodies.set(fn, readBody(program, fn, fn.body));
  }
  nameReturnedGuards(bodies);
  const taken = findTakenLocks(bodies, exceptions);
  const closureLocks = findClosureLocks(bodies);

  const nestings = new Map<string, Nesting>();
  const add = (nesting: Nesting) => {
    if (!nesting.taken.waits || exceptions.explain(nesting)) return;
    const { held, heldAt, taken, path } = nesting;
    const key = [held.name, heldAt, taken.name, taken.kind, path[0]!.place, path[1]?.id].join("|");
    if ((nestings.get(key)?.path.length ?? Infinity) > path.length) nestings.set(key, nesting);
  };
  const collect = (it: Body, held: Lock, heldAt: string, action: Action, life: Life, isClosure: boolean) => {
    const isMeanwhile = (other: Action) =>
      other.later === action.later && isWithin(other.node, action.node, life, isClosure);
    for (const other of it.locks) {
      if (isMeanwhile(other)) add({ held, heldAt, taken: other.lock, path: [stepOf(it.fn, other.node)] });
    }
    for (const call of it.calls) {
      if (!isMeanwhile(call)) continue;
      for (const target of call.targets) {
        for (const { lock, path } of taken.get(target)?.values() ?? []) {
          add({ held, heldAt, taken: lock, path: [stepOf(it.fn, call.node), ...path] });
        }
      }
    }
  };

  for (const it of bodies.values()) {
    for (const guard of it.guards) collect(it, guard.lock, stepOf(it.fn, guard.node).place, guard, guard.life, false);
    for (const call of it.calls) {
      const locks = call.targets.flatMap((target) => closureLocks.get(target) ?? []);
      if (locks.length === 0) continue;
      for (const closure of argumentsOf(call.node)) {
        if (closure.type !== "closure_expression") continue;
        const life = { from: closure.startIndex, to: closure.endIndex };
        const action = { node: closure, later: findLater(closure, it.body) };
        for (const { lock, at } of locks) collect(it, lock, `${at}, which calls the closure`, action, life, true);
      }
    }
  }
  return [...nestings.values()];
}

function stepOf(fn: Fn, node: Node): Step {
  return { id: fn.id, place: `${fn.file}:${node.startPosition.row + 1} (${fn.id})` };
}

function readBody(program: Program, fn: Fn, body: Node): Body {
  const scope = new Scope(program, fn);
  const result: Body = { fn, body, locks: [], guards: [], calls: [], parameterCalls: [] };
  for (const node of descendantsOf(body, "call_expression")) {
    const later = findLater(node, body);
    const lock = readLock(node, scope, program);
    if (lock) {
      result.locks.push({ node, later, lock });
      result.guards.push({ node, later, lock, life: readLife(node, body) });
      continue;
    }
    const called = calledBy(node);
    if (called.type === "identifier" && fn.parameters.has(called.text)) {
      result.parameterCalls.push({ node, name: called.text });
    }
    const targets = findTargets(node, scope, program);
    if (targets.length === 0) continue;
    result.calls.push({ node, later, targets });
    const source = targets.find((it) => /Guard\b/.test(it.returns));
    if (source) {
      const kind = source.returns.includes("Write") ? "write" : source.returns.includes("Read") ? "read" : "mutex";
      const returned: Lock = { name: returnedBy(source), kind, waits: true };
      result.guards.push({ node, later, lock: returned, life: readLife(node, body) });
    }
  }
  return result;
}

/** The functions that a call can mean */
function findTargets(call: Node, scope: Scope, program: Program): Fn[] {
  const name = calledName(call);
  const method = readMethodCall(call);
  if (method) {
    const receiver = withoutGuards(program, scope.typeOf(method.receiver));
    const targets = program.findMethods(receiver, name);
    if (targets.length > 0 || STANDARD_TYPE.test(headOf(receiver))) return targets;
    if (receiver || COMMON_METHODS.has(name)) return [];
    const guesses = program.withName(name).filter((it) => it.parameters.has("self") && it.body);
    return new Set(guesses.map((it) => it.trait ?? it.owner)).size <= MAX_GUESSES ? guesses : [];
  }
  // A closure in a variable or a field
  if (!name || (!method && scope.hasVariable(name))) return [];
  const path = calledBy(call).text;
  if (!path.includes("::")) return program.findFree(name, scope.fn.file);
  const parent = path.slice(0, path.lastIndexOf("::"));
  const owner = scope.ownerInPath(parent);
  if (/^[A-Z]/.test(owner)) return program.findMethods(owner, name);
  const free = program.withName(name).filter((it) => !it.owner);
  const module = lastName(parent);
  const inModule = free.filter((it) => it.file.endsWith(`/${module}.rs`) || it.file.endsWith(`/${module}/mod.rs`));
  if (inModule.length > 0) return inModule;
  return free.length === 1 && /^(?:super|crate|self)\b/.test(path) ? free : [];
}

function returnedBy(fn: Fn): string {
  return `${fn.id}()`;
}

/** The guard that a function returns belongs to the lock that it takes */
function nameReturnedGuards(bodies: Map<Fn, Body>): void {
  const sources = new Map<string, string>();
  for (const { fn, guards } of bodies.values()) {
    if (/Guard\b/.test(fn.returns) && guards[0]) sources.set(returnedBy(fn), guards[0].lock.name);
  }
  for (const { guards } of bodies.values()) {
    for (const guard of guards) {
      const seen = new Set<string>();
      let { name } = guard.lock;
      while (sources.has(name) && !seen.has(name)) {
        seen.add(name);
        name = sources.get(name)!;
      }
      guard.lock = { ...guard.lock, name };
    }
  }
}

/** Every lock that a function takes on its own thread, with one way to get there */
function findTakenLocks(bodies: Map<Fn, Body>, exceptions: Exceptions): Map<Fn, Map<string, Way>> {
  const taken = new Map<Fn, Map<string, Way>>();
  const callers = new Map<Fn, { fn: Fn; node: Node }[]>();
  const queue = new Set<Fn>();
  for (const [fn, { locks, calls }] of bodies) {
    const ways = new Map<string, Way>();
    for (const { node, later, lock } of locks) {
      if (!later) getOrInsert(ways, keyOf(lock), () => ({ lock, path: [stepOf(fn, node)] }));
    }
    taken.set(fn, ways);
    if (ways.size > 0) queue.add(fn);
    for (const { node, later, targets } of calls) {
      if (later) continue;
      for (const target of targets) getOrInsert(callers, target, () => []).push({ fn, node });
    }
  }
  // A set hands out what is added while it is read
  for (const fn of queue) {
    queue.delete(fn);
    for (const caller of callers.get(fn) ?? []) {
      const ways = taken.get(caller.fn)!;
      const before = ways.size;
      const step = stepOf(caller.fn, caller.node);
      for (const [key, way] of taken.get(fn)!) {
        if (ways.has(key)) continue;
        const path = [step, ...way.path];
        if (!exceptions.isImpossible(path)) ways.set(key, { lock: way.lock, path });
      }
      if (ways.size > before) queue.add(caller.fn);
    }
  }
  return taken;
}

function keyOf(lock: Lock): string {
  return `${lock.name}|${lock.kind}|${lock.waits}`;
}

/** Which locks a function has while it calls a closure that it was given */
function findClosureLocks(bodies: Map<Fn, Body>): Map<Fn, ClosureLock[]> {
  const found = new Map<Fn, ClosureLock[]>();
  const add = (fn: Fn, it: ClosureLock): boolean => {
    const known = getOrInsert(found, fn, () => []);
    if (known.some((other) => other.parameter === it.parameter && other.lock.name === it.lock.name)) return false;
    known.push(it);
    return true;
  };
  for (const { fn, guards, parameterCalls } of bodies.values()) {
    for (const { node, lock, life } of guards) {
      for (const call of parameterCalls) {
        if (isWithin(call.node, node, life, false)) add(fn, { parameter: call.name, lock, at: stepOf(fn, node).place });
      }
    }
  }
  for (let isChanged = true; isChanged; ) {
    isChanged = false;
    for (const { fn, body, calls, parameterCalls } of bodies.values()) {
      for (const { node, targets } of calls) {
        const locks = targets.flatMap((it) => found.get(it) ?? []);
        if (locks.length === 0) continue;
        // It hands on its closure, or calls it in a closure of its own
        const handedOn = argumentsOf(node).filter((it) => it.type === "identifier").map((it) => it.text);
        const called = parameterCalls
          .filter((it) => closuresAround(it.node, body).some((closure) => closure.parent?.parent?.id === node.id))
          .map((it) => it.name);
        for (const parameter of [...handedOn.filter((it) => fn.parameters.has(it)), ...called]) {
          for (const { lock, at } of locks) isChanged = add(fn, { parameter, lock, at }) || isChanged;
        }
      }
    }
  }
  return found;
}

/** Whether something happens while a guard or a closure lives */
function isWithin(other: Node, node: Node, life: Life, isClosure: boolean): boolean {
  if (other.id === node.id || other.endIndex <= life.from || other.startIndex >= life.to) return false;
  if (other.startIndex >= life.from) return true;
  // The guard is an argument of the call. In a closure it is gone when the call goes on.
  const isAround = other.startIndex <= node.startIndex && other.endIndex >= node.endIndex;
  return !isClosure && isAround && closuresAround(node, other).length === 0;
}

function closuresAround(node: Node, top: Node): Node[] {
  const closures: Node[] = [];
  for (let it = node.parent; it && it.id !== top.id; it = it.parent) {
    if (it.type === "closure_expression") closures.push(it);
  }
  return closures;
}

/** The closure or async block around a node that runs later, or on another thread */
function findLater(node: Node, top: Node): number | undefined {
  let closure: Node | undefined;
  for (let it: Node | null = node; it && it.id !== top.id; it = it.parent) {
    if (it.type === "closure_expression" || it.type === "async_block") closure = it;
    if (closure && it.type === "call_expression" && RUNS_LATER.test(calledName(it))) return closure.id;
  }
  return undefined;
}
