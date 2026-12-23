# yb guide

`yb` is the native CLI that drives `yabai` for tiling, spaces, borders, apps and TUIs. The generated command and
flag reference is in [usage.md](usage.md); this guide covers what yb does, how it is configured and how to set it
up.

## Spaces and screens

There are ten spaces, labelled `s1`…`s10`.

- **Two screens:** `s1`–`s5` on the built-in screen, `s6`–`s10` on the external one.
- **Built-in screen alone:** all ten on it, so every key still works. Plug the external screen back in and
  `s6`–`s10` move back, windows and all.

`yb spaces` enforces this. It runs at yabai's start and whenever a screen is added, removed or moved. It creates
and removes spaces as needed, and never removes one that holds windows: it moves them first.

## The menu bar strip

`yb bar` prints one numbered square per space that exists, built-in screen first, a dot, then the external screen:

| Square        | Meaning                                              |
| ------------- | ---------------------------------------------------- |
| Filled white  | On screen and focused (where the keyboard is)        |
| Outline       | On screen, not focused (what the other screen shows) |
| Filled dimmed | Not on any space                                     |

The strip is a small colour image (drawn with `resvg`), so it looks the same on both screens; without `resvg` it
falls back to SF Symbols, which turn all white on the unfocused screen.

## TUIs

`yb tui <name>` opens a terminal tool in its own Ghostty window: floating, centred on the focused screen, 875×600
unless `--width` and `--height` say otherwise. The window closes when the tool quits (`q`, or Esc in tools that
quit on Esc, such as `psc`'s picker); Esc is never taken away from the tool. Running it again while its window is
open focuses that window (it is titled `tui:<name>`); opening another TUI closes it, so one is shown at a time.
Without yabai the window still opens, just not floated or moved.

Ghostty 1.3+ AppleScript Automation access is required for TUI lifecycle operations; an AppleScript denial prints
an error before mutating any TUI or adding rules. Without yabai the TUI still opens, focuses, and closes natively
through Ghostty, but is not placed. When yabai is present, exact placement waits for a uniquely matching
`tui:<name>` window correlated against the pre-launch snapshot; an ambiguous or unconfirmed window is left open
cleanly instead of geometry-correcting or focusing an unrelated Ghostty window.

## Configuration

yb reads optional settings from `$XDG_CONFIG_HOME/yb/config.toml`, else `~/.config/yb/config.toml` (an empty
`XDG_CONFIG_HOME` counts as unset).

| Key                               | Variable         | What it sets                                                                                |
| --------------------------------- | ---------------- | ------------------------------------------------------------------------------------------- |
| `borders.bin` (`[borders]` `bin`) | `YB_BORDERS_BIN` | The `borders` executable (default `~/.local/share/janky-borders/bin/borders`)               |
| `browser.id` (`[browser]` `id`)   | `YB_BROWSER_ID`  | The default browser bundle id (default: the `https` handler in LaunchServices, else Safari) |

`borders.bin` takes an absolute path (`~` is not expanded). Precedence for each key: a non-empty environment variable, then the config file, then the built-in default. An
empty variable counts as unset. Unknown keys and tables are ignored, so an older yb reads a newer file. A missing
file means defaults with no log line; an unreadable or malformed file means defaults plus one `yb.log` line
`config: <path>: <parser message>` per run, without changing the exit code.

On its first run, when yb's state folder (`$XDG_STATE_HOME/yb`, else `~/.local/state/yb/`) does not exist and the old folder `~/.local/state/dots/` does, yb
creates the new folder and copies whichever of `yabai-bin`, `border` and `yabai-sudoers.sha256` exist there. It
copies only: the old files stay, logs start fresh, and once the new folder exists the migration never runs again.

## Another yabai build (macOS 27)

yabai 7.1.25 rejects macOS 27, so its scripting addition loads and does nothing. Until a release supports it, a
fork can stand in ([asmvik/yabai#2802](https://github.com/asmvik/yabai/issues/2802) lists the offsets; read the
fork's diff before building it). The `yb use` choice lives in `~/.local/state/yb/yabai-bin`; `yb which` prints the
binary `yb run` starts (the choice, else `/opt/homebrew/bin/yabai`), and `yb load-sa` loads the chosen binary's
scripting addition. Switching is:

1. Build the fork outside the repo and copy `bin/yabai` somewhere that lasts, e.g. `~/.local/share/yabai-fork/`.
2. Stop yabai first: `launchctl bootout gui/$(id -u)/dev.mise.yabai`. Changing Accessibility while yabai runs
   freezes the screen until it exits.
3. Grant the new binary Accessibility (System Settings → Privacy & Security → Accessibility, **+**).
4. `yb use ~/.local/share/yabai-fork/yabai` (asks for your password once, for the sudoers rule), then
   `launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/dev.mise.yabai.plist` and `killall Dock`.
5. Check `/usr/bin/log show --last 5m --style compact --predicate 'process == "Dock" AND eventMessage CONTAINS "[yabai-sa]"'`
   shows "Detected Golden Gate" and every target found.

**macOS 27.3: windows stay put on fn + ⇧ + 1…0**

Since 27.3, WindowManager rejects the call yabai moves windows with, and yabai still exits 0
([asmvik/yabai#2853](https://github.com/asmvik/yabai/issues/2853)). To check:

```sh
/usr/bin/log show --last 5m --style compact --predicate \
  'process == "WindowManager" AND eventMessage CONTAINS "Rejecting bridged window management operation"'
```

The Dock may still move windows, so the build must ask the scripting addition first: in `src/space_manager.c`,
`space_manager_move_window_to_space` and `space_manager_move_window_list_to_space` call their `scripting_addition_…`
counterpart and return when it succeeds. The build in use is
[AhsanFazal/yabai](https://github.com/AhsanFazal/yabai) at `ad8d5ad` plus that patch, kept in
`~/.local/share/yabai-fork-27.3/` next to the binary. Build it for arm64 only and sign it
(`lipo -thin arm64`, `codesign -fs - -i yabai`), or macOS may not honour the Accessibility grant.

Even then a window cannot go straight to a hidden space on the other screen. `yb move` sends it through that
screen's visible space, and logs "did not reach" to `yb.log` when the window is not where it should be.

**To go back to Homebrew's yabai**

`yb use brew` goes back to Homebrew's yabai, the same way.

```sh
yb use brew
launchctl kickstart -k gui/$(id -u)/dev.mise.yabai
killall Dock
```

After a macOS update, check the fork still matches the new Dock before trusting it.

## Troubleshooting

| Symptom                                            | Check                                                                                                            |
| -------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| Which key did what                                 | `yb log -f`: each fn key, its yb call and result, and yabai's window events                                      |
| A fn key does nothing                              | `~/.local/state/yb/yb.log` has the failed yabai call; `yb space 1` in a terminal shows the error                 |
| Spaces still slide, or the scratchpad does nothing | The scripting addition is not loaded: `yb load-sa`; if it fails, run `yb sa` (or see the macOS 27 section)       |
| fn + ⇧ + 1…0 leaves the window where it was        | `yb.log` says "did not reach": macOS refused the move (see the macOS 27.3 note above)                            |
| Spaces out of order on a screen                    | `yb spaces` moves them back into label order (needs the scripting addition)                                      |
| Wrong number of spaces, or labels missing          | `yb spaces`, then `yabai -m query --spaces \| jq '.[] \| {index, label, display}'`                               |
| No outline on the focused window                   | borders missed a change (e.g. left fullscreen through Mission Control): `rm ~/.local/state/yb/border; yb border` |
| The menu bar strip is stale or missing             | `yb bar` in a terminal shows what the plugin gets                                                                |
