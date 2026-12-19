use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use tempfile::TempDir;
use yb_core::wire::encode;

use super::process::Process;
use super::socket::Socket;
use super::{Output, Yabai, connect, resolve_bin};
use crate::env::Env;

fn write_exec_script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    let mut perms = fs::metadata(&path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&path, perms).unwrap();
    path
}

#[test]
fn socket_sends_the_same_bytes_as_encode() {
    let dir = TempDir::new().unwrap();
    let sock_path = dir.path().join("yabai.socket");
    let listener = UnixListener::bind(&sock_path).unwrap();

    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut received = Vec::new();
        stream.read_to_end(&mut received).unwrap();
        stream.write_all(b"ok\n").unwrap();
        received
    });

    let transport = Socket::new(sock_path, Process::new(PathBuf::from("/nonexistent/yabai")));
    let out = transport.send(&["window", "--focus", "west"]);
    let received = server.join().unwrap();

    assert_eq!(received, encode(&["window", "--focus", "west"]));
    assert_eq!(
        out,
        Output {
            code: 0,
            stdout: b"ok\n".to_vec(),
            stderr: Vec::new(),
        }
    );
}

#[test]
fn socket_failure_reply_is_exit_1_with_text() {
    let dir = TempDir::new().unwrap();
    let sock_path = dir.path().join("yabai.socket");
    let listener = UnixListener::bind(&sock_path).unwrap();

    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut received = Vec::new();
        stream.read_to_end(&mut received).unwrap();
        stream.write_all(b"\x07nope").unwrap();
    });

    let transport = Socket::new(sock_path, Process::new(PathBuf::from("/nonexistent/yabai")));
    let out = transport.send(&["window", "--focus", "west"]);
    server.join().unwrap();

    assert_eq!(
        out,
        Output {
            code: 1,
            stdout: Vec::new(),
            stderr: b"nope".to_vec(),
        }
    );
}

#[test]
fn socket_reads_a_split_reply_to_eof() {
    let dir = TempDir::new().unwrap();
    let sock_path = dir.path().join("yabai.socket");
    let listener = UnixListener::bind(&sock_path).unwrap();

    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut received = Vec::new();
        stream.read_to_end(&mut received).unwrap();
        let total = 204_800usize;
        let payload = vec![b'x'; total];
        for chunk in payload.chunks(7 * 1024) {
            stream.write_all(chunk).unwrap();
            stream.flush().unwrap();
            thread::sleep(Duration::from_millis(1));
        }
    });

    let transport = Socket::new(sock_path, Process::new(PathBuf::from("/nonexistent/yabai")));
    let out = transport.send(&["query", "--windows"]);
    server.join().unwrap();

    assert_eq!(out.code, 0);
    assert_eq!(out.stdout.len(), 204_800);
    assert_eq!(out.stderr, b"");
}

#[test]
fn missing_socket_falls_back_to_process() {
    let dir = TempDir::new().unwrap();
    let script = write_exec_script(dir.path(), "fake-yabai", r#"printf '%s\n' "$*""#);
    let missing_sock = dir.path().join("does-not-exist.socket");

    let transport = Socket::new(missing_sock, Process::new(script));
    let out = transport.send(&["query", "--spaces"]);

    assert_eq!(out.code, 0);
    assert_eq!(out.stdout, b"-m query --spaces\n");
}

#[test]
fn stale_socket_falls_back() {
    let dir = TempDir::new().unwrap();
    let script = write_exec_script(dir.path(), "fake-yabai", r#"printf '%s\n' "$*""#);
    let stale_sock = dir.path().join("stale.socket");
    let listener = UnixListener::bind(&stale_sock).unwrap();
    drop(listener);
    assert!(stale_sock.exists());

    // On macOS, a concurrent test spawning a subprocess can briefly inherit the
    // listener fd in the window between socket() and FIOCLEX; wait until the
    // socket is genuinely stale (ECONNREFUSED) before exercising Socket::send.
    let mut refused = false;
    for _ in 0..50 {
        if let Err(err) = std::os::unix::net::UnixStream::connect(&stale_sock)
            && err.kind() == std::io::ErrorKind::ConnectionRefused
        {
            refused = true;
            break;
        }
        thread::sleep(Duration::from_millis(2));
    }
    assert!(refused, "stale socket never reached ECONNREFUSED");

    let transport = Socket::new(stale_sock, Process::new(script));
    let out = transport.send(&["query", "--spaces"]);

    assert_eq!(out.code, 0);
    assert_eq!(out.stdout, b"-m query --spaces\n");
}

#[test]
fn no_retry_after_send() {
    let dir = TempDir::new().unwrap();
    let marker = dir.path().join("fallback-ran");
    let script = write_exec_script(
        dir.path(),
        "fake-yabai",
        &format!("touch '{}' && printf 'fallback\\n'", marker.display()),
    );
    let sock_path = dir.path().join("yabai.socket");
    let listener = UnixListener::bind(&sock_path).unwrap();

    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut received = Vec::new();
        stream.read_to_end(&mut received).unwrap();
        // Close without writing any reply bytes.
    });

    let transport = Socket::new(sock_path, Process::new(script));
    let out = transport.send(&["window", "--close"]);
    server.join().unwrap();

    assert_eq!(out.code, 0);
    assert_eq!(out.stdout, b"");
    assert!(!marker.exists());
}

#[test]
fn dots_yabai_selects_process_and_resolve_bin_precedence() {
    let dir = TempDir::new().unwrap();
    let script = write_exec_script(dir.path(), "recording-yabai", r#"printf 'stub:%s\n' "$*""#);

    // Unique fake user so the socket path is isolated in /tmp and cleaned up afterwards.
    let fake_user = format!("yb_test_{}", std::process::id());
    let sock_path = PathBuf::from(format!("/tmp/yabai_{fake_user}.socket"));
    let _ = fs::remove_file(&sock_path);
    let listener = UnixListener::bind(&sock_path).unwrap();
    listener.set_nonblocking(true).unwrap();

    let hit = Arc::new(AtomicBool::new(false));
    let hit_flag = Arc::clone(&hit);
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);
    let server = thread::spawn(move || {
        while !stop_flag.load(Ordering::Relaxed) {
            if listener.accept().is_ok() {
                hit_flag.store(true, Ordering::SeqCst);
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
    });

    let env = Env::default()
        .with("USER", &fake_user)
        .with("DOTS_YABAI", script.to_str().unwrap());
    let out = connect(&env).send(&["query", "--spaces"]);

    stop.store(true, Ordering::Relaxed);
    server.join().unwrap();
    let _ = fs::remove_file(&sock_path);

    assert_eq!(out.code, 0);
    assert_eq!(out.stdout, b"stub:-m query --spaces\n");
    assert!(!hit.load(Ordering::SeqCst));

    // resolve_bin precedence: DOTS_YABAI > yabai-bin file > /opt/homebrew/bin/yabai
    assert_eq!(
        resolve_bin(&Env::default().with("DOTS_YABAI", "/x")),
        PathBuf::from("/x")
    );

    let state_dir = dir.path().join(".local/state/dots");
    fs::create_dir_all(&state_dir).unwrap();
    fs::write(state_dir.join("yabai-bin"), "/custom/yabai\nignored second line\n").unwrap();
    assert_eq!(
        resolve_bin(&Env::default().with("HOME", dir.path().to_str().unwrap())),
        PathBuf::from("/custom/yabai")
    );

    assert_eq!(
        resolve_bin(&Env::default().with("HOME", dir.path().join("empty-home").to_str().unwrap())),
        PathBuf::from("/opt/homebrew/bin/yabai")
    );
}

#[test]
fn process_spawn_failure_returns_127_with_message() {
    let missing = PathBuf::from("/nonexistent/yb-yabai-missing");
    let out = Process::new(missing.clone()).send(&["query", "--spaces"]);

    assert_eq!(out.code, 127);
    assert_eq!(out.stdout, b"");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.starts_with(&format!("yb: cannot run {}:", missing.display())));
}
