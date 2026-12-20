#!/usr/bin/env bun
// A stand-in for `yabai -m` that keeps displays, spaces, labels and windows in a JSON file, so specs can
// check what `yb spaces` leaves behind. Usage: bun fake-yabai.ts <state.json> -m <domain> ...
// Selectors: a space is a number (index) or a label; a display is its arrangement index.
// Every mutating call is appended to state.calls. Destroying a space that holds windows fails, like
// losing them would. FAKE_NO_SA=1 refuses what needs the scripting addition (create, destroy, move a
// space to a screen or within one). A space with fullscreen: true is a native-fullscreen app's space; ids in state.sticky are
// sticky windows, which yabai lists on every space of their screen. state.focused is the focused window and
// state.floating the floating ones. Windows move as on macOS 27.3: a window cannot go straight to a hidden
// space on another screen (yabai exits 0 and it stays). FAKE_REJECT_MOVES=1 ignores every window move that way,
// like a yabai that still uses the call 27.3 rejects.
import { readFileSync, writeFileSync } from "node:fs";

export interface FakeSpace { id: number; label: string; display: number; windows: number[]; fullscreen?: boolean; focus?: boolean; visible?: boolean }
export interface FakeState { displays: { id: number; index: number }[]; spaces: FakeSpace[]; nextId: number; calls: string[]; sticky?: number[]; focused?: number; floating?: number[]; apps?: Record<string, string> }

const [statePath, , domain, ...rest] = process.argv.slice(2);
const state: FakeState = JSON.parse(readFileSync(statePath!, "utf8"));

// Spaces of a screen yabai no longer reports (it was just unplugged) come last, as they briefly do in yabai.
const ordered = () => {
  const known = new Set(state.displays.map((d) => d.index));
  return [
    ...[...state.displays].sort((a, b) => a.index - b.index).flatMap((d) => state.spaces.filter((s) => s.display === d.index)),
    ...state.spaces.filter((s) => !known.has(s.display)),
  ];
};
const indexOf = (s: FakeSpace) => ordered().indexOf(s) + 1;
const space = (sel: string): FakeSpace => {
  const list = ordered();
  const hit = /^\d+$/.test(sel) ? list[Number(sel) - 1] : list.find((s) => s.label === sel);
  if (!hit) fail(`could not locate space ${sel}`);
  return hit!;
};
const display = (sel: string) => {
  const hit = state.displays.find((d) => String(d.index) === sel);
  if (!hit) fail(`could not locate display ${sel}`);
  return hit!.index;
};
function fail(message: string): never {
  console.error(message);
  process.exit(1);
}
const done = () => {
  state.calls.push([domain, ...rest].join(" "));
  // keep each display's spaces contiguous, in arrangement order
  state.spaces = ordered();
  writeFileSync(statePath!, JSON.stringify(state));
  process.exit(0);
};

if (domain === "query") {
  if (rest[0] === "--displays") {
    console.log(JSON.stringify(state.displays.map((d) => ({ id: d.id, index: d.index, frame: { x: (d.index - 1) * 1000, y: 0, w: 1000, h: 800 }, spaces: ordered().filter((s) => s.display === d.index).map(indexOf) }))));
  } else if (rest[0] === "--spaces") {
    console.log(JSON.stringify(ordered().map((s) => ({ id: s.id, index: indexOf(s), label: s.label, display: s.display, windows: s.windows, "is-native-fullscreen": s.fullscreen ?? false, "has-focus": s.focus ?? false, "is-visible": s.visible ?? s.focus ?? false }))));
  } else if (rest[0] === "--windows") {
    const ids = [...new Set(state.spaces.flatMap((s) => s.windows))];
    if (rest[1] === "--window") {
      const id = rest[2] ? Number(rest[2]) : state.focused;
      const on = state.spaces.find((s) => s.windows.includes(id!));
      if (!on) fail("could not locate the window to act on!");
      console.log(JSON.stringify({ id, space: indexOf(on!), display: on!.display, "is-floating": (state.floating ?? []).includes(id!) }));
      process.exit(0);
    }
    console.log(JSON.stringify(ids.map((id) => ({ id, app: state.apps?.[String(id)] ?? "App", "is-sticky": (state.sticky ?? []).includes(id) }))));
  } else fail(`unsupported query ${rest.join(" ")}`);
  process.exit(0);
}

const needsSa = (domain === "space" && (rest[0] === "--create" || rest[1] === "--destroy" || rest[1] === "--display" || rest[1] === "--move"));
if (needsSa && process.env.FAKE_NO_SA === "1") fail("cannot focus space due to an error with the scripting-addition.");
// yabai 7.1.25 on macOS 27: the addition loads but rejects the OS, so these exit 0 and change nothing.
if (needsSa && process.env.FAKE_NOOP_SA === "1") process.exit(0);

if (domain === "space" && rest[0] === "--create") {
  state.spaces.push({ id: state.nextId++, label: "", display: display(rest[1] ?? "1"), windows: [] });
  done();
}
if (domain === "space" && rest[1] === "--destroy") {
  const s = space(rest[0]!);
  if (s.windows.some((w) => !(state.sticky ?? []).includes(w))) fail(`space ${rest[0]} holds windows`);
  if (state.spaces.filter((x) => x.display === s.display).length === 1) fail("cannot destroy the last space");
  state.spaces = state.spaces.filter((x) => x !== s);
  done();
}
if (domain === "space" && rest[1] === "--display") {
  const s = space(rest[0]!);
  if (state.spaces.filter((x) => x.display === s.display).length === 1) fail("cannot move the last space");
  state.spaces = [...state.spaces.filter((x) => x !== s), { ...s, display: display(rest[2]!) }];
  done();
}
// --move prev|next swaps a space with its neighbour on the same screen.
if (domain === "space" && rest[1] === "--move") {
  const s = space(rest[0]!);
  const mates = ordered().filter((x) => x.display === s.display);
  const other = mates[mates.indexOf(s) + (rest[2] === "prev" ? -1 : 1)];
  if (!other) fail(`cannot move space ${rest[0]} ${rest[2]}`);
  const [i, j] = [state.spaces.indexOf(s), state.spaces.indexOf(other!)];
  [state.spaces[i], state.spaces[j]] = [other!, s];
  done();
}
if (domain === "space" && rest[1] === "--label") {
  const s = space(rest[0]!);
  for (const x of state.spaces) if (x.label === rest[2]) x.label = "";
  s.label = rest[2]!;
  done();
}
if (domain === "window" && rest[1] === "--space") {
  const id = Number(rest[0]);
  const from = state.spaces.find((s) => s.windows.includes(id));
  if (!from) fail(`could not locate window ${id}`);
  const to = space(rest[2]!);
  const snapsBack = to.display !== from!.display && !(to.visible ?? to.focus);
  if (process.env.FAKE_REJECT_MOVES === "1" || snapsBack) done();
  // Crossing screens relies on tiling to reposition the window; a floating one stays where it is.
  if (to.display !== from!.display && (state.floating ?? []).includes(id)) done();
  from!.windows = from!.windows.filter((w) => w !== id);
  to.windows.push(id);
  done();
}
// --move abs:x:y puts a floating window on the visible space of the screen at that point.
if (domain === "window" && rest[1] === "--move") {
  const id = Number(rest[0]);
  if (!(state.floating ?? []).includes(id)) fail("cannot move a managed window.");
  const screen = Math.floor(Number(rest[2]!.split(":")[1]) / 1000) + 1;
  const to = state.spaces.find((s) => s.display === screen && (s.visible ?? s.focus));
  for (const s of state.spaces) s.windows = s.windows.filter((w) => w !== id);
  to!.windows.push(id);
  done();
}
if (domain === "space" && rest[0] === "--focus") {
  const to = space(rest[1]!);
  for (const s of state.spaces) {
    s.focus = s === to;
    if (s.display === to.display) s.visible = s === to;
  }
  done();
}
fail(`unsupported: ${[domain, ...rest].join(" ")}`);
