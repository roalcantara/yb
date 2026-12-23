//! Scripting addition and yabai build commands (`sa`, `update`, `use`, `run`, `load-sa`).

use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write};
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use sha2::{Digest as _, Sha256};
use tempfile::NamedTempFile;
use yb_core::rules::{next_boot_args, sudoers_rule};

use crate::ctx::{Ctx, is_executable_file};

const HOMEBREW_YABAI: &str = "/opt/homebrew/bin/yabai";

fn sha256_file_hex(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let digest = Sha256::digest(&bytes);
    let mut hex = String::with_capacity(64);
    for byte in digest {
        let _ = write!(hex, "{byte:02x}");
    }
    Some(hex)
}

fn current_user(ctx: &Ctx) -> String {
    if let Some(user) = ctx.env.get_non_empty("USER") {
        return user.to_owned();
    }
    Command::new("id")
        .arg("-un")
        .output()
        .ok()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .unwrap_or_default()
}

fn current_uid() -> String {
    Command::new("id")
        .arg("-u")
        .output()
        .ok()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .unwrap_or_default()
}

/// Runs `yb sa` / `yb update` against the currently selected `yabai` binary.
#[must_use]
pub fn setup_sa(ctx: &Ctx) -> i32 {
    setup_sa_for(ctx.yabai.bin(), ctx)
}

fn setup_sa_for(yabai: &Path, ctx: &Ctx) -> i32 {
    let sudo = ctx.env.get_non_empty("YB_SUDO").unwrap_or("sudo");
    let visudo = ctx.env.get_non_empty("YB_VISUDO").unwrap_or("visudo");
    let target = ctx
        .env
        .get_non_empty("YB_SUDOERS")
        .unwrap_or("/private/etc/sudoers.d/yabai");
    let stamp = ctx.state_dir().join("yabai-sudoers.sha256");

    let mut out = io::stdout().lock();
    let mut err = io::stderr().lock();

    if !is_executable_file(yabai) {
        let _ = writeln!(err, "yb sa: yabai not found at {}; install it first", yabai.display());
        return 0;
    }

    let Some(hash) = sha256_file_hex(yabai) else {
        let _ = writeln!(err, "yb sa: could not hash {}", yabai.display());
        return 0;
    };

    let yabai_str = yabai.display().to_string();
    let user = current_user(ctx);
    let rule = sudoers_rule(&user, &hash, &yabai_str);
    let stamp_want = format!("{hash} {yabai_str}");

    let up_to_date = Path::new(target).exists()
        && fs::read_to_string(&stamp).is_ok_and(|text| text.trim_end_matches(['\r', '\n']) == stamp_want);

    if !up_to_date {
        let written = NamedTempFile::new().and_then(|mut tmp| {
            writeln!(tmp, "{rule}")?;
            tmp.flush()?;
            Ok(tmp)
        });
        if let Ok(tmp) = written {
            let tmp_path = tmp.path();

            let visudo_ok = Command::new(visudo)
                .arg("-cf")
                .arg(tmp_path)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|st| st.success());

            if visudo_ok {
                let installed = Command::new(sudo)
                    .args(["install", "-m", "0440", "-o", "root", "-g", "wheel"])
                    .arg(tmp_path)
                    .arg(target)
                    .status()
                    .is_ok_and(|st| st.success());
                if installed {
                    let _ = fs::create_dir_all(ctx.state_dir());
                    let _ = fs::write(&stamp, format!("{stamp_want}\n"));
                    let _ = writeln!(out, "yb sa: sudoers rule written for yabai {hash}");
                } else {
                    let _ = writeln!(err, "yb sa: could not write {target}");
                }
            } else {
                let _ = writeln!(err, "yb sa: visudo rejected the rule; {target} left as it was");
            }
        } else {
            let _ = writeln!(err, "yb sa: could not write {target}");
        }
    }

    let csrutil = ctx.env.get_non_empty("YB_CSRUTIL").unwrap_or("csrutil");
    let sip = Command::new(csrutil)
        .arg("status")
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    if sip.contains("status: enabled") {
        let _ = writeln!(
            err,
            "yb sa: SIP is fully on. Boot into Recovery, run: csrutil enable --without fs --without debug --without nvram, then reboot"
        );
        return 0;
    }

    let nvram = ctx.env.get_non_empty("YB_NVRAM").unwrap_or("nvram");
    let nvram_stdout = Command::new(nvram)
        .arg("boot-args")
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();

    if let Some(updated_args) = next_boot_args(&nvram_stdout) {
        let ok = Command::new(sudo)
            .args(["nvram", &format!("boot-args={updated_args}")])
            .status()
            .is_ok_and(|st| st.success());
        if ok {
            let _ = writeln!(
                out,
                "yb sa: added -arm64e_preview_abi to boot-args; reboot for the scripting addition"
            );
        } else {
            let _ = writeln!(err, "yb sa: could not set boot-args");
        }
    }

    0
}

/// Runs `yb use <brew|path>`: selects the yabai build and refreshes its sudoers rule.
#[must_use]
pub fn use_yabai(bin_arg: &str, ctx: &Ctx) -> i32 {
    let binfile = ctx.state_dir().join("yabai-bin");
    let chosen = if bin_arg == "brew" {
        let _ = fs::remove_file(&binfile);
        PathBuf::from(HOMEBREW_YABAI)
    } else {
        let path = Path::new(bin_arg);
        if !is_executable_file(path) {
            let _ = writeln!(io::stderr().lock(), "yb use: {bin_arg} is not an executable file");
            return 1;
        }
        let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let _ = fs::create_dir_all(ctx.state_dir());
        let _ = fs::write(&binfile, format!("{}\n", abs.display()));
        abs
    };

    let _ = writeln!(io::stdout().lock(), "yb use: yabai is now {}", chosen.display());
    let _ = setup_sa_for(&chosen, ctx);
    let uid = current_uid();
    let _ = writeln!(
        io::stdout().lock(),
        "yb use: restart it with: launchctl kickstart -k gui/{uid}/dev.mise.yabai"
    );
    0
}

/// Runs `yb which`: prints the yabai binary `yb run` starts.
#[must_use]
pub fn which(ctx: &Ctx) -> i32 {
    let bin = crate::yabai::resolve_bin(&ctx.env);
    let _ = writeln!(io::stdout().lock(), "{}", bin.display());
    0
}

/// Runs `yb run`: replaces this process with the chosen `yabai` binary via `exec`.
#[must_use]
pub fn run_yabai(ctx: &Ctx) -> i32 {
    let bin = ctx.yabai.bin();
    let err = Command::new(bin).exec();
    let msg = format!("cannot run {}: {err}", bin.display());
    let _ = writeln!(io::stderr().lock(), "yb: {msg}");
    ctx.log(&msg);
    127
}

/// Runs `yb load-sa`: `<YB_SUDO or sudo> -n <bin> --load-sa`.
#[must_use]
pub fn load_sa(ctx: &Ctx) -> i32 {
    let sudo = ctx.env.get_non_empty("YB_SUDO").unwrap_or("sudo");
    match Command::new(sudo)
        .arg("-n")
        .arg(ctx.yabai.bin())
        .arg("--load-sa")
        .status()
    {
        Ok(st) => st.code().unwrap_or(1),
        Err(_) => 127,
    }
}
