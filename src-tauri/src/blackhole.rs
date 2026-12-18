//! Installs BlackHole 2ch, the virtual cable on macOS, when the user asks for it
//! in Setup. Hushy does not ship BlackHole (it is GPL-3.0, by Existential Audio):
//! it downloads the official signed package at that click, checks it against
//! the hash pinned here and its signature, and runs Apple's installer behind
//! macOS's own administrator prompt. Uses only tools macOS ships with.
//!
//! To move to a newer BlackHole, change `VERSION` and `SHA256` together. The
//! Homebrew cask `blackhole-2ch` publishes both.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const VERSION: &str = "0.7.1";
const SHA256: &str = "57b540f27a3e29c37e310e01bee0fdfab76733087e47f997ef9dccf851400dcf";
/// Part of the package's Developer ID Installer signature.
const SIGNER: &str = "Existential Audio";

/// What Setup shows while the install runs.
#[derive(Clone, Copy, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Progress {
    Downloading,
    Installing,
}

/// Why it did not install. `Cancelled` is the user closing the password prompt,
/// which Setup does not show as a problem.
#[derive(Debug, PartialEq, serde::Serialize)]
#[serde(tag = "kind", content = "message", rename_all = "lowercase")]
pub enum Failure {
    Cancelled,
    Failed(String),
}

fn failed(message: impl Into<String>) -> Failure {
    Failure::Failed(message.into())
}

/// Downloads, checks and installs BlackHole, telling `progress` each stage.
/// Blocks for as long as the download and the password prompt take.
pub fn install(progress: impl Fn(Progress)) -> Result<(), Failure> {
    let dir = std::env::temp_dir().join(format!("hushy-blackhole-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| failed(format!("Could not make a folder: {e}")))?;
    let result = (|| {
        progress(Progress::Downloading);
        let pkg = download(&dir)?;
        check_hash(&pkg)?;
        check_signature(&pkg)?;
        progress(Progress::Installing);
        run_installer(&pkg)
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

fn url() -> String {
    format!("https://existential.audio/downloads/BlackHole2ch-{VERSION}.pkg")
}

fn run(program: &str, args: &[&str]) -> Result<Output, Failure> {
    Command::new(program)
        .args(args)
        .output()
        .map_err(|e| failed(format!("Could not run {program}: {e}")))
}

fn download(dir: &Path) -> Result<PathBuf, Failure> {
    let pkg = dir.join("BlackHole2ch.pkg");
    let (target, url) = (pkg.to_string_lossy(), url());
    let args = ["-fsSL", "--proto", "=https", "--max-time", "300", "-o", &target, &url];
    let output = run("/usr/bin/curl", &args)?;
    if !output.status.success() {
        return Err(failed(
            "Could not download BlackHole. Check your internet connection and try again",
        ));
    }
    Ok(pkg)
}

fn check_hash(pkg: &Path) -> Result<(), Failure> {
    let output = run("/usr/bin/shasum", &["-a", "256", &pkg.to_string_lossy()])?;
    let text = String::from_utf8_lossy(&output.stdout);
    if hash_matches(&text) {
        Ok(())
    } else {
        Err(failed("The downloaded BlackHole did not match the expected file, so it was not installed"))
    }
}

/// Whether `shasum` output, `<hash>  <file>`, gives the pinned hash.
fn hash_matches(shasum: &str) -> bool {
    shasum
        .split_whitespace()
        .next()
        .is_some_and(|hash| hash.eq_ignore_ascii_case(SHA256))
}

fn check_signature(pkg: &Path) -> Result<(), Failure> {
    let output = run("/usr/sbin/pkgutil", &["--check-signature", &pkg.to_string_lossy()])?;
    let text = String::from_utf8_lossy(&output.stdout);
    if output.status.success() && signature_ok(&text) {
        Ok(())
    } else {
        Err(failed("The downloaded BlackHole is not signed by Existential Audio, so it was not installed"))
    }
}

/// Whether `pkgutil --check-signature` output shows a Developer ID Installer
/// signature from Existential Audio.
fn signature_ok(pkgutil: &str) -> bool {
    pkgutil.lines().any(|line| line.contains("Developer ID Installer:") && line.contains(SIGNER))
}

/// Installs behind macOS's administrator prompt, then restarts the audio
/// service so that the new device shows without a restart of the computer.
fn run_installer(pkg: &Path) -> Result<(), Failure> {
    let script = [
        "on run argv",
        "do shell script \"/usr/sbin/installer -pkg \" & quoted form of (item 1 of argv) & \" -target / && /usr/bin/killall coreaudiod\" with prompt \"Hushy wants to install BlackHole, the virtual cable that carries your voice to other apps.\" with administrator privileges",
        "end run",
    ];
    let mut args = Vec::new();
    for line in script {
        args.extend(["-e", line]);
    }
    let path = pkg.to_string_lossy();
    args.push(&path);
    let output = run("/usr/bin/osascript", &args)?;
    if output.status.success() {
        return Ok(());
    }
    Err(installer_failure(&String::from_utf8_lossy(&output.stderr)))
}

/// osascript reports a closed password prompt as error -128.
fn installer_failure(stderr: &str) -> Failure {
    if stderr.contains("(-128)") {
        Failure::Cancelled
    } else {
        failed("BlackHole could not be installed. Try again, or install it from existential.audio")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pinned_hash_is_matched_in_shasum_output() {
        assert!(hash_matches(&format!("{SHA256}  /tmp/BlackHole2ch.pkg\n")));
        assert!(hash_matches(&format!("{}  x", SHA256.to_uppercase())));
        assert!(!hash_matches("0000  /tmp/BlackHole2ch.pkg"));
        assert!(!hash_matches(""));
    }

    #[test]
    fn only_an_existential_audio_installer_signature_passes() {
        let good = "Package \"BlackHole2ch.pkg\":\n   Status: signed by a developer certificate issued by Apple for distribution\n   Notarization: trusted by the Apple notary service\n   Certificate Chain:\n    1. Developer ID Installer: Existential Audio Inc. (TEAMID1234)\n";
        assert!(signature_ok(good));
        assert!(!signature_ok("Status: no signature"));
        assert!(!signature_ok("1. Developer ID Installer: Someone Else (XXXX)"));
        assert!(!signature_ok("1. Developer ID Application: Existential Audio Inc."));
    }

    #[test]
    fn a_closed_password_prompt_is_a_cancel() {
        let stderr = "0:200: execution error: User canceled. (-128)\n";
        assert_eq!(installer_failure(stderr), Failure::Cancelled);
        assert!(matches!(installer_failure("installer: Error"), Failure::Failed(_)));
    }

    #[test]
    fn it_downloads_the_pinned_version_over_https() {
        assert_eq!(url(), "https://existential.audio/downloads/BlackHole2ch-0.7.1.pkg");
    }
}
