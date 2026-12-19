//! Command-line specification and argument parsing via `usage-rs`.

use usage_rs::completion::Completion;
use usage_rs::{Cli, Subcommands};

/// Root CLI definition for `yb`.
#[derive(Cli, Debug)]
#[usage(
    bin = "yb",
    // Release builds carry their version in YB_VERSION (docs/adr/0001-releases.md); Cargo.toml stays at 0.0.0.
    version = match option_env!("YB_VERSION") {
        Some(v) => v,
        None => env!("CARGO_PKG_VERSION"),
    },
    about = "Yabai actions for the fn layer",
    completion,
    example = "yb space 6",
    example = "yb move 3 --stay",
    example = "yb focus west"
)]
pub struct YbCli {
    #[usage(subcommand)]
    pub command: Command,
}

/// Every `yb` subcommand (36 commands plus `completion`).
#[derive(Subcommands, Debug)]
#[expect(dead_code, reason = "command fields read by handlers in Tasks 6-14")]
pub enum Command {
    /// Focus a space: 1-10 (labels s1-s10), next, prev or recent
    Space {
        #[usage(choices("1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "next", "prev", "recent"))]
        target: String,
    },

    /// Move the focused window to a space and follow it
    Move {
        #[usage(choices("1", "2", "3", "4", "5", "6", "7", "8", "9", "10"))]
        n: String,
        /// Stay on the current space
        #[usage(long)]
        stay: bool,
    },

    /// Focus the window that way, or the screen that way at the edge
    Focus {
        #[usage(choices("west", "east", "north", "south"), value_hint = ValueHint::Other)]
        dir: String,
    },

    /// Swap the focused window with its neighbour
    Swap {
        #[usage(choices("west", "east", "north", "south"), value_hint = ValueHint::Other)]
        dir: String,
    },

    /// Send the focused window to the screen that way and follow it
    SendDisplay {
        #[usage(choices("west", "east", "north", "south"), value_hint = ValueHint::Other)]
        dir: String,
    },

    /// Focus the screen that way
    Screen {
        #[usage(choices("west", "east", "north", "south"), value_hint = ValueHint::Other)]
        dir: String,
    },

    /// Colour the outline: amber while the focused window is zoomed (fn + f / fn + ⌥f), else the gradient
    Border,

    /// Set the split the focused window shares with its neighbour: vertical = side by side, horizontal = one above the other; toggle without one
    Split {
        #[usage(choices("vertical", "horizontal"))]
        orientation: Option<String>,
    },

    /// Arrange the focused window and its neighbour: side by side (left/right) or one above the other (up/down), focused on that side
    Arrange {
        #[usage(choices("left", "right", "up", "down"), value_hint = ValueHint::Other)]
        dir: String,
    },

    /// Toggle the space between tiled (bsp) and floating; a stacked space goes back to tiled
    Layout,

    /// Toggle tiled or floating
    Float,

    /// Toggle floating, on top, on every space of its screen
    Pin,

    /// Fill the space (full) or the parent split (parent)
    Zoom {
        #[usage(choices("full", "parent"))]
        kind: String,
    },

    /// Toggle the scratchpad window
    Scratchpad {
        /// Send the focused window to the scratchpad instead
        #[usage(long)]
        send: bool,
    },

    /// Narrower (w-), wider (w+), shorter (h-) or taller (h+)
    Resize {
        #[usage(choices("w-", "w+", "h-", "h+"))]
        step: String,
    },

    /// Balance the split sizes
    Balance,

    /// Rotate the layout 90 degrees, clockwise (cw, default) or counter-clockwise (ccw)
    Rotate {
        #[usage(default = "cw", choices("cw", "ccw"))]
        direction: String,
    },

    /// Close the focused window
    Close,

    /// Open an app by name
    App { name: String },

    /// Open a new tab in the default browser's front window, or a new window of it
    Browser {
        /// Open a new browser window on the focused screen
        #[usage(long)]
        window: bool,
    },

    /// Open a new Ghostty window (launches Ghostty when it is not running)
    Term,

    /// Toggle the Ghostty Quick Terminal overlay
    Quick,

    /// Open Neovim in a new Ghostty window
    Nvim,

    /// Open the kb System command (lock, sleep, restart)
    System,

    /// Open the kb Hotkeys command
    Hotkeys,

    /// Open Raycast Notes
    Notes,

    /// Open a TUI in a floating Ghostty window centred on the focused screen (config/tuis.toml)
    ///
    /// The window is titled tui:<name>; a second call focuses it. It closes when the tool exits.
    Tui {
        /// The TUI's name, as in config/tuis.toml
        name: String,
        /// What to run, through the login shell
        #[usage(long)]
        command: String,
        /// Window width in points
        #[usage(long, default = "875")]
        width: String,
        /// Window height in points
        #[usage(long, default = "600")]
        height: String,
        /// Wait for a key before the window closes (for one-shot commands)
        #[usage(long)]
        pause: bool,
    },

    /// Show the tiling trace (~/.local/state/dots/tiling.log): keys, yb calls, yabai events
    Log {
        /// Keep following new lines
        #[usage(short = 'f', long)]
        follow: bool,
    },

    /// Trace a yabai event (yabairc signals call this)
    Event { name: String },

    #[usage(help = "Print the space strip for the SwiftBar plugin (config/swiftbar)")]
    Bar {
        /// Print the strip as SVG in this colour instead (for checks)
        #[usage(long, value_name = "colour")]
        svg: Option<String>,
    },

    /// Keep ten labelled spaces: s1-s5 built-in, s6-s10 external (all ten on one screen)
    Spaces,

    /// Set up the scripting addition: sudoers rule for --load-sa and the arm64e boot argument
    Sa,

    /// Alias of sa
    Update,

    /// Choose the yabai binary the agent runs and --load-sa loads, then refresh the sudoers rule
    Use {
        /// brew (the default), or the path of a yabai build
        bin: String,
    },

    /// Run the chosen yabai (the launchd agent's program)
    Run,

    /// Load the chosen yabai's scripting addition, never waiting for a password (yabairc)
    LoadSa,

    /// Generate shell completion scripts
    Completion(Completion),
}

impl Command {
    /// Canonical kebab-case command name as typed on the CLI.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Space { .. } => "space",
            Self::Move { .. } => "move",
            Self::Focus { .. } => "focus",
            Self::Swap { .. } => "swap",
            Self::SendDisplay { .. } => "send-display",
            Self::Screen { .. } => "screen",
            Self::Border => "border",
            Self::Split { .. } => "split",
            Self::Arrange { .. } => "arrange",
            Self::Layout => "layout",
            Self::Float => "float",
            Self::Pin => "pin",
            Self::Zoom { .. } => "zoom",
            Self::Scratchpad { .. } => "scratchpad",
            Self::Resize { .. } => "resize",
            Self::Balance => "balance",
            Self::Rotate { .. } => "rotate",
            Self::Close => "close",
            Self::App { .. } => "app",
            Self::Browser { .. } => "browser",
            Self::Term => "term",
            Self::Quick => "quick",
            Self::Nvim => "nvim",
            Self::System => "system",
            Self::Hotkeys => "hotkeys",
            Self::Notes => "notes",
            Self::Tui { .. } => "tui",
            Self::Log { .. } => "log",
            Self::Event { .. } => "event",
            Self::Bar { .. } => "bar",
            Self::Spaces => "spaces",
            Self::Sa => "sa",
            Self::Update => "update",
            Self::Use { .. } => "use",
            Self::Run => "run",
            Self::LoadSa => "load-sa",
            Self::Completion(_) => "completion",
        }
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::{Command, YbCli};

    fn parse(words: &[&str]) -> Result<YbCli, String> {
        let argv: Vec<&OsStr> = words.iter().map(OsStr::new).collect();
        YbCli::try_parse_from(&argv).map_err(|err| format!("{err:?}"))
    }

    #[test]
    fn accepts_every_choice() {
        let space_choices = [
            "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "next", "prev", "recent",
        ];
        for choice in space_choices {
            assert!(parse(&["yb", "space", choice]).is_ok(), "space {choice}");
        }
        for n in ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"] {
            assert!(parse(&["yb", "move", n]).is_ok(), "move {n}");
            assert!(parse(&["yb", "move", n, "--stay"]).is_ok(), "move {n} --stay");
        }
        for cmd in ["focus", "swap", "send-display", "screen"] {
            for dir in ["west", "east", "north", "south"] {
                assert!(parse(&["yb", cmd, dir]).is_ok(), "{cmd} {dir}");
            }
        }
        assert!(parse(&["yb", "split"]).is_ok());
        for orientation in ["vertical", "horizontal"] {
            assert!(parse(&["yb", "split", orientation]).is_ok(), "split {orientation}");
        }
        for dir in ["left", "right", "up", "down"] {
            assert!(parse(&["yb", "arrange", dir]).is_ok(), "arrange {dir}");
        }
        for kind in ["full", "parent"] {
            assert!(parse(&["yb", "zoom", kind]).is_ok(), "zoom {kind}");
        }
        for step in ["w-", "w+", "h-", "h+"] {
            assert!(parse(&["yb", "resize", step]).is_ok(), "resize {step}");
        }
        for dir in ["cw", "ccw"] {
            assert!(parse(&["yb", "rotate", dir]).is_ok(), "rotate {dir}");
        }

        // Defaults: rotate -> "cw", tui -> width "875" height "600"
        let rot = parse(&["yb", "rotate"]).unwrap();
        let Command::Rotate { direction } = rot.command else {
            panic!("expected Rotate, got {:?}", rot.command);
        };
        assert_eq!(direction, "cw");

        let tui = parse(&["yb", "tui", "x", "--command", "c"]).unwrap();
        let Command::Tui {
            name,
            command,
            width,
            height,
            pause,
        } = tui.command
        else {
            panic!("expected Tui, got {:?}", tui.command);
        };
        assert_eq!(name, "x");
        assert_eq!(command, "c");
        assert_eq!(width, "875");
        assert_eq!(height, "600");
        assert!(!pause);
    }
}
