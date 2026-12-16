//! CLI sign-in through the server's SSO console page.
//!
//! The CLI makes a PKCE verifier, opens the console's CLI sign-in page with its S256 challenge,
//! and gets back a one-time code: through a redirect to a loopback listener, or pasted by the
//! person when no local browser can reach the listener (`--no-browser`, SSH sessions).
use super::{
  client::{ApiClient, CliCancelled},
  prompt,
};
use crate::constants::api;
use anyhow::{Context, Result, bail};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::Method;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::Duration;
use tokio::{
  io::{AsyncReadExt, AsyncWriteExt},
  net::TcpListener,
};

/// Same as the server's code lifetime; after this the code is useless anyway.
const WAIT: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Copy)]
pub enum Purpose {
  Login,
  Reauth,
}

impl Purpose {
  fn as_str(self) -> &'static str {
    match self {
      Self::Login => "login",
      Self::Reauth => "reauth",
    }
  }
}

/// The console URL for CLI SSO sign-in, when the server signs people in through SSO.
pub async fn login_url(client: &ApiClient) -> Result<Option<String>> {
  let status = client
    .request(Method::GET, api::bootstrap::STATUS, None)
    .await?;
  Ok(
    status
      .get("cliLoginUrl")
      .and_then(Value::as_str)
      .map(str::to_owned),
  )
}

/// No local browser can reach a loopback listener: asked for, or running over SSH.
pub fn no_browser(requested: bool) -> bool {
  requested
    || std::env::var_os("ONEKEY_NO_BROWSER").is_some()
    || std::env::var_os("SSH_CONNECTION").is_some()
}

fn random_base64url() -> Result<String> {
  let mut bytes = [0_u8; 32];
  getrandom::fill(&mut bytes).map_err(|error| anyhow::anyhow!("random: {error}"))?;
  Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// Runs the browser approval and returns `{code, verifier}` ready to send to the server.
pub async fn approve(
  login_url: &str,
  purpose: Purpose,
  no_browser: bool,
) -> Result<Value> {
  let verifier = random_base64url()?;
  let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
  let mut url = reqwest::Url::parse(login_url).context("the server sent an invalid sign-in URL")?;
  url
    .query_pairs_mut()
    .append_pair("challenge", &challenge)
    .append_pair("purpose", purpose.as_str());
  let code = if no_browser {
    eprintln!("Open this page in a browser where you are signed in with SSO:\n\n  {url}\n");
    let mut prompt = tokio::task::spawn_blocking(|| prompt::text("Code:", CliCancelled::Login));
    tokio::select! {
      result = &mut prompt => result.context("code prompt task failed")??.trim().to_owned(),
      signal = tokio::signal::ctrl_c() => {
        signal?;
        return Err(CliCancelled::Login.into());
      }
    }
  } else {
    let listener = TcpListener::bind(("127.0.0.1", 0))
      .await
      .context("could not listen on 127.0.0.1 for the sign-in callback")?;
    let state = random_base64url()?;
    url
      .query_pairs_mut()
      .append_pair("port", &listener.local_addr()?.port().to_string())
      .append_pair("state", &state);
    eprintln!("Opening your browser to approve with SSO. If it does not open, visit:\n\n  {url}\n");
    open_browser(url.as_str());
    tokio::select! {
      result = tokio::time::timeout(WAIT, receive_code(&listener, &state)) => {
        result.map_err(|_| anyhow::anyhow!("timed out waiting for the browser sign-in"))??
      }
      signal = tokio::signal::ctrl_c() => {
        signal?;
        return Err(CliCancelled::Login.into());
      }
    }
  };
  if code.is_empty() {
    bail!("No code entered.");
  }
  Ok(json!({"code": code, "verifier": verifier}))
}

fn open_browser(url: &str) {
  // ponytail: platform opener; failure is fine, the URL is printed above.
  let mut command = if cfg!(target_os = "macos") {
    std::process::Command::new("open")
  } else if cfg!(windows) {
    let mut command = std::process::Command::new("rundll32");
    command.arg("url.dll,FileProtocolHandler");
    command
  } else {
    std::process::Command::new("xdg-open")
  };
  let _ = command
    .arg(url)
    .stdin(std::process::Stdio::null())
    .stdout(std::process::Stdio::null())
    .stderr(std::process::Stdio::null())
    .spawn();
}

/// Accepts loopback connections until one carries `/callback?code=…&state=<ours>`.
async fn receive_code(
  listener: &TcpListener,
  state: &str,
) -> Result<String> {
  loop {
    let (mut stream, _) = listener.accept().await?;
    let mut buffer = vec![0_u8; 8192];
    let read = match stream.read(&mut buffer).await {
      Ok(read) => read,
      Err(_) => continue,
    };
    let request = String::from_utf8_lossy(&buffer[..read]);
    let code = parse_callback(&request, state);
    let body = if code.is_some() {
      "Approved. Return to your terminal; you can close this tab."
    } else {
      "Not a OneKey sign-in callback."
    };
    let status = if code.is_some() {
      "200 OK"
    } else {
      "400 Bad Request"
    };
    let _ = stream
      .write_all(
        format!(
          "HTTP/1.1 {status}\r\ncontent-type: text/plain; charset=utf-8\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
          body.len()
        )
        .as_bytes(),
      )
      .await;
    if let Some(code) = code {
      return Ok(code);
    }
  }
}

fn parse_callback(
  request: &str,
  state: &str,
) -> Option<String> {
  let target = request.strip_prefix("GET ")?.split_whitespace().next()?;
  let url = reqwest::Url::parse(&format!("http://127.0.0.1{target}")).ok()?;
  if url.path() != "/callback" {
    return None;
  }
  let mut code = None;
  let mut state_matches = false;
  for (key, value) in url.query_pairs() {
    match key.as_ref() {
      "code" => code = Some(value.into_owned()),
      "state" => state_matches = value == state,
      _ => {}
    }
  }
  code.filter(|_| state_matches)
}

#[cfg(test)]
mod tests {
  use super::parse_callback;

  #[test]
  fn callback_needs_matching_state() {
    let ok = "GET /callback?code=dsc_abc&state=s1 HTTP/1.1\r\nHost: x\r\n\r\n";
    assert_eq!(parse_callback(ok, "s1").as_deref(), Some("dsc_abc"));
    assert_eq!(parse_callback(ok, "other"), None);
    assert_eq!(
      parse_callback("GET /favicon.ico HTTP/1.1\r\n\r\n", "s1"),
      None
    );
    assert_eq!(
      parse_callback("GET /callback?code=dsc_abc HTTP/1.1\r\n\r\n", "s1"),
      None
    );
  }
}
