# yb

Native macOS window-management CLI for `yabai`, written in Rust.

[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![CI](https://img.shields.io/github/actions/workflow/status/roalcantara/yb/ci.yml)](https://github.com/roalcantara/yb/actions)

## About

`yb` is a single native binary for driving `yabai` from Karabiner hotkeys and yabai signals. It talks directly to
yabai's Unix domain socket, parses replies in-process, and needs no shell, `jq`, or `usage` runtime on `PATH`.

## Features

- **Direct socket transport**: speaks yabai's binary client protocol over `/tmp/yabai_$USER.socket`, falling back to
  spawning `yabai -m` when connecting fails or `YB_YABAI` is set.
- **Self-contained CLI**: command parsing and shell completions are built in via `usage-rs`, pinned in `Cargo.lock`.
- **Full command set**: 37 subcommands covering spaces, window focus/move/swap, layout, borders, apps, TUI windows,
  status bar rendering, scripting addition checks, and tracing.
- **Zero-panic error path**: failures append a structured line to `yb.log` and exit with the underlying status code.

## Installation

From a Brewfile (Homebrew Bundle), or with cargo directly:

```ruby
cargo "yb", source: "https://github.com/roalcantara/yb?tag=vX.Y.Z"
```

```bash
cargo install --locked --git https://github.com/roalcantara/yb --tag vX.Y.Z yb
```

Release binaries and their notes (the changelog) are on the
[releases page](https://github.com/roalcantara/yb/releases). A build from source reports version `0.0.0`; release
binaries report their own.

Each archive has a SHA-256 file and a signed proof that this repository's CI built it:

```bash
gh attestation verify "yb-X.Y.Z-<target>.tar.gz" --repo roalcantara/yb
```

`<target>` is one of `aarch64-apple-darwin` or `x86_64-apple-darwin`.

### Requirements

- macOS with `yabai`.
- Rust 1.91 or newer to build from source.

## Usage

```bash
yb focus west
yb move 3 --stay
yb border
```

### More Examples

```bash
yb space 2
yb float
yb zoom full
yb completion zsh
```

## Documentation

- [docs/guide.md](docs/guide.md): spaces and screens, the menu bar strip, TUIs, configuration, another yabai build
  and troubleshooting.
- [docs/usage.md](docs/usage.md): generated command and flag reference (`yb.usage.kdl`).
- [docs/benchmarks.md](docs/benchmarks.md): latency benchmarks against the zsh `yb` implementation.
- [docs/adr/](docs/adr/): architecture decision records.
- [docs/superpowers/](docs/superpowers/): design specs, implementation plans, and spikes.
- Coding agents working on `yb` start at [AGENTS.md](AGENTS.md).

## Contributing

Contributions are welcome. Follow the workflow and conventions in [AGENTS.md](AGENTS.md).

### Development Setup

```bash
git clone https://github.com/roalcantara/yb && cd yb
mise run setup
```

### Running Tests

```bash
mise run gate        # tests, clippy, build, acceptance (macOS), hk checks, cargo-deny, docs
mise run gate --fast # tests and clippy only
mise run audit       # coverage, gitleaks history, cargo-deny, zizmor, rustdoc
mise run accept      # run yb's behaviour suite against target/release/yb
mise run bench       # benchmark border, event, and float against the live yabai socket
```

## Roadmap

See [docs/superpowers/plans/2026-12-19-yb-rust.md](docs/superpowers/plans/2026-12-19-yb-rust.md) for the port and
cutover plan.

## Acknowledgments

Built on:

- [yabai](https://github.com/koekeishiya/yabai): tiling window manager for macOS
- [usage](https://usage.jdx.dev/) and [usage-rs](https://crates.io/crates/usage-rs): CLI specification and shell
  completions
- [mise](https://mise.jdx.dev/) and [hk](https://hk.jdx.dev/): tool versions, project tasks, git hooks and quality gates

## License

yb is licensed under the MIT license. See the [`LICENSE`](LICENSE) file for more information.
