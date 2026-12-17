//! Local encryption keys for saved CLI state (`session-key`, `run-cache-key`).
//!
//! On macOS the keys live in the login keychain, so a copy of the data directory (a
//! backup, a sync folder, an archive sent by mistake) cannot decrypt the saved session
//! or run cache. Items are written and read through Apple's `/usr/bin/security`, which
//! owns them; a new `onekey` build therefore never triggers a keychain access prompt.
//!
//! The key stays in its file elsewhere, with `ONEKEY_KEYCHAIN=off`, or when the keychain
//! cannot be written (for example a locked keychain over SSH). A key file left by an
//! older version moves into the keychain the next time it is read.

use crate::utils::private_file;
use anyhow::{Context, Result};
use std::{fs, io::ErrorKind, path::Path};
use zeroize::Zeroizing;

pub const ENV_KEYCHAIN: &str = "ONEKEY_KEYCHAIN";

/// Where a key is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Location {
  Keychain,
  File,
  Missing,
}

impl Location {
  pub fn as_str(self) -> &'static str {
    match self {
      Self::Keychain => "keychain",
      Self::File => "file",
      Self::Missing => "none",
    }
  }
}

/// Reads a key, moving a key file into the keychain when the keychain is in use.
pub fn read(path: &Path) -> Result<Option<Zeroizing<Vec<u8>>>> {
  read_with(path, true)
}

/// Reads a key without changing where it is stored.
pub fn read_only(path: &Path) -> Result<Option<Zeroizing<Vec<u8>>>> {
  read_with(path, false)
}

fn read_with(
  path: &Path,
  migrate: bool,
) -> Result<Option<Zeroizing<Vec<u8>>>> {
  if keychain::enabled()
    && let Some(key) = keychain::get(path)?
  {
    return Ok(Some(key));
  }
  let key = match fs::read(path) {
    Ok(key) => Zeroizing::new(key),
    Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
    Err(error) => return Err(error).with_context(|| format!("failed to read {}", path.display())),
  };
  if migrate && keychain::enabled() && keychain::store(path, &key).is_ok() {
    // Remove the file only once the keychain returns the same key.
    if keychain::get(path)
      .ok()
      .flatten()
      .is_some_and(|stored| stored[..] == key[..])
    {
      let _ = fs::remove_file(path);
    }
  }
  Ok(Some(key))
}

/// Stores a newly generated key: in the keychain when possible, else in a new file.
/// The file is never overwritten; if another process created it first, `Ok(false)`.
pub fn store_new(
  path: &Path,
  key: &[u8],
) -> Result<bool> {
  if keychain::enabled() && keychain::store(path, key).is_ok() {
    return Ok(true);
  }
  match private_file::write(path, key, false) {
    Ok(()) => Ok(true),
    Err(_) if path.exists() => Ok(false),
    Err(error) => Err(error),
  }
}

/// Removes the key from the keychain and its file. True if either held it.
pub fn remove(path: &Path) -> Result<bool> {
  let from_keychain = keychain::enabled() && keychain::delete(path)?;
  let from_file = match fs::remove_file(path) {
    Ok(()) => true,
    Err(error) if error.kind() == ErrorKind::NotFound => false,
    Err(error) => {
      return Err(error).with_context(|| format!("failed to remove {}", path.display()));
    }
  };
  Ok(from_keychain || from_file)
}

pub fn location(path: &Path) -> Location {
  if keychain::enabled() && matches!(keychain::get(path), Ok(Some(_))) {
    Location::Keychain
  } else if path.exists() {
    Location::File
  } else {
    Location::Missing
  }
}

#[cfg(target_os = "macos")]
mod keychain {
  use anyhow::{Result, bail};
  use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
  };
  use zeroize::Zeroizing;

  const SECURITY: &str = "/usr/bin/security";
  const SERVICE: &str = "OneKey CLI";
  /// `security` exit status when no matching item exists.
  const NOT_FOUND: i32 = 44;

  pub fn enabled() -> bool {
    !matches!(
      std::env::var(super::ENV_KEYCHAIN).as_deref(),
      Ok("off" | "0" | "false")
    )
  }

  /// One keychain item per key file, so profiles and data directories stay separate.
  fn account(path: &Path) -> String {
    std::path::absolute(path)
      .unwrap_or_else(|_| path.to_path_buf())
      .display()
      .to_string()
  }

  pub fn get(path: &Path) -> Result<Option<Zeroizing<Vec<u8>>>> {
    let output = Command::new(SECURITY)
      .args([
        "find-generic-password",
        "-s",
        SERVICE,
        "-a",
        &account(path),
        "-w",
      ])
      .stdin(Stdio::null())
      .output()?;
    if output.status.code() == Some(NOT_FOUND) {
      return Ok(None);
    }
    if !output.status.success() {
      bail!(
        "could not read OneKey's key from the macOS keychain ({}). Unlock the keychain with \
         `security unlock-keychain`, or set ONEKEY_KEYCHAIN=off and sign in again",
        String::from_utf8_lossy(&output.stderr).trim()
      );
    }
    let stdout = Zeroizing::new(output.stdout);
    let text = std::str::from_utf8(&stdout)?.trim();
    Ok(Some(Zeroizing::new(hex::decode(text)?)))
  }

  /// Adds or replaces the item. The key goes to `security` on stdin's prompt, not argv.
  pub fn store(
    path: &Path,
    key: &[u8],
  ) -> Result<()> {
    use std::os::unix::process::CommandExt;
    let encoded = Zeroizing::new(hex::encode(key));
    let mut command = Command::new(SECURITY);
    // Without a controlling terminal `security` reads the password from stdin; with one,
    // it would prompt on the terminal instead.
    // SAFETY: setsid is async-signal-safe and touches no memory of the parent.
    unsafe {
      command.pre_exec(|| {
        nix::unistd::setsid()
          .map(drop)
          .map_err(std::io::Error::from)
      });
    }
    let mut child = command
      .args([
        "add-generic-password",
        "-U",
        "-s",
        SERVICE,
        "-a",
        &account(path),
        "-l",
        "OneKey CLI local key",
        "-w",
      ])
      .stdin(Stdio::piped())
      .stdout(Stdio::null())
      .stderr(Stdio::piped())
      .spawn()?;
    {
      // `-w` last makes `security` prompt for the password twice (entry and confirmation).
      let mut stdin = child.stdin.take().expect("piped stdin");
      let line = Zeroizing::new(format!("{}\n{}\n", encoded.as_str(), encoded.as_str()));
      stdin.write_all(line.as_bytes())?;
    }
    let output = child.wait_with_output()?;
    if !output.status.success() {
      bail!(
        "could not save OneKey's key in the macOS keychain ({})",
        String::from_utf8_lossy(&output.stderr).trim()
      );
    }
    Ok(())
  }

  pub fn delete(path: &Path) -> Result<bool> {
    let output = Command::new(SECURITY)
      .args([
        "delete-generic-password",
        "-s",
        SERVICE,
        "-a",
        &account(path),
      ])
      .stdin(Stdio::null())
      .output()?;
    match output.status.code() {
      Some(0) => Ok(true),
      Some(NOT_FOUND) => Ok(false),
      _ => bail!(
        "could not remove OneKey's key from the macOS keychain ({})",
        String::from_utf8_lossy(&output.stderr).trim()
      ),
    }
  }
}

#[cfg(not(target_os = "macos"))]
mod keychain {
  use anyhow::Result;
  use std::path::Path;
  use zeroize::Zeroizing;

  // ponytail: macOS only; Windows Credential Manager / Linux Secret Service when asked for.
  pub fn enabled() -> bool {
    false
  }
  pub fn get(_: &Path) -> Result<Option<Zeroizing<Vec<u8>>>> {
    Ok(None)
  }
  pub fn store(
    _: &Path,
    _: &[u8],
  ) -> Result<()> {
    Ok(())
  }
  pub fn delete(_: &Path) -> Result<bool> {
    Ok(false)
  }
}

#[cfg(test)]
mod tests {
  #[test]
  fn cargo_keeps_tests_out_of_the_keychain() {
    assert_eq!(
      std::env::var(super::ENV_KEYCHAIN).as_deref(),
      Ok("off"),
      ".cargo/config.toml must set ONEKEY_KEYCHAIN=off for tests"
    );
  }

  /// Uses the real macOS keychain: `ONEKEY_KEYCHAIN=on cargo test -- --ignored keychain_round_trip`.
  #[cfg(target_os = "macos")]
  #[test]
  #[ignore = "writes to the login keychain"]
  fn keychain_round_trip_and_file_migration() {
    use super::*;
    assert_eq!(std::env::var(ENV_KEYCHAIN).as_deref(), Ok("on"));
    let directory = tempfile::TempDir::new().unwrap();
    let path = directory.path().join("session-key");
    assert!(store_new(&path, &[7; 32]).unwrap());
    assert!(!path.exists(), "a new key goes to the keychain, not a file");
    assert_eq!(location(&path), Location::Keychain);
    assert_eq!(read(&path).unwrap().unwrap()[..], [7; 32]);
    assert!(remove(&path).unwrap());
    assert_eq!(location(&path), Location::Missing);

    // A key file from an older version moves into the keychain when read.
    fs::write(&path, [9; 32]).unwrap();
    assert_eq!(read_only(&path).unwrap().unwrap()[..], [9; 32]);
    assert!(path.exists(), "read_only never moves the key");
    assert_eq!(read(&path).unwrap().unwrap()[..], [9; 32]);
    assert!(!path.exists());
    assert_eq!(location(&path), Location::Keychain);
    assert!(remove(&path).unwrap());
  }
}
