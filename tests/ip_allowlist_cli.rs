use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use serde_json::{Value, json};
use std::{
  process::{Command, Output, Stdio},
  sync::{Arc, Mutex},
};
use tempfile::TempDir;

#[derive(Default)]
struct Mock {
  entries: Vec<Value>,
  writes: Vec<Value>,
  deny: bool,
}
type Shared = Arc<Mutex<Mock>>;

async fn read(State(state): State<Shared>) -> (StatusCode, Json<Value>) {
  let state = state.lock().unwrap();
  if state.deny {
    return (
      StatusCode::FORBIDDEN,
      Json(json!({"error":{"IP_NOT_ALLOWED":"IP address denied"}})),
    );
  }
  (
    StatusCode::OK,
    Json(json!({"data":{"entries":state.entries,"currentIp":"127.0.0.1","currentIpAllowed":true}})),
  )
}

async fn write(
  State(state): State<Shared>,
  Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
  let mut state = state.lock().unwrap();
  state.writes.push(body.clone());
  let entries = body["entries"].as_array().unwrap();
  if !entries.is_empty()
    && !entries.iter().any(|e| e["cidr"] == "127.0.0.1/32")
    && body["confirmLockout"] != true
  {
    return (
      StatusCode::CONFLICT,
      Json(json!({"error":{"IP_ALLOWLIST_LOCKOUT":"This list rejects your IP."}})),
    );
  }
  state.entries = entries.clone();
  (
    StatusCode::OK,
    Json(json!({"data":{"entries":state.entries,"currentIp":"127.0.0.1","currentIpAllowed":true}})),
  )
}

async fn start() -> (Shared, String, tokio::task::JoinHandle<()>) {
  let state = Arc::new(Mutex::new(Mock::default()));
  let router = Router::new()
    .route(
      "/api/v1/auth/session",
      get(|| async { Json(json!({"data":{"email":"owner@example.com"}})) }),
    )
    .route("/api/v1/projects/alpha/ip-allowlist", get(read).put(write))
    .with_state(state.clone());
  let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
  let url = format!("http://{}", listener.local_addr().unwrap());
  let task = tokio::spawn(async {
    axum::serve(listener, router).await.unwrap();
  });
  (state, url, task)
}

fn run(
  url: &str,
  args: &[&str],
) -> Output {
  let dir = TempDir::new().unwrap();
  Command::new(env!("CARGO_BIN_EXE_onekey"))
    .args([
      "--server",
      url,
      "--data-dir",
      dir.path().to_str().unwrap(),
      "--json",
      "project",
      "ip-allowlist",
    ])
    .args(args)
    .env("ONEKEY_TOKEN", "dbc_ip-policy-command-test")
    .stdin(Stdio::null())
    .output()
    .unwrap()
}
fn success(output: Output) -> Value {
  assert!(output.status.success(), "{output:?}");
  serde_json::from_slice(&output.stdout).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn list_add_remove_clear_preserve_entries_and_normalize_addresses() {
  let (state, url, task) = start().await;
  state.lock().unwrap().entries = vec![json!({"cidr":"127.0.0.1/32","note":"existing"})];
  let listed = success(run(&url, &["list", "alpha"]));
  assert_eq!(listed["entries"][0]["note"], "existing");
  assert!(state.lock().unwrap().writes.is_empty());
  let added = success(run(
    &url,
    &[
      "add",
      "alpha",
      "192.0.2.1",
      "192.0.2.1/32",
      "::ffff:10.0.0.0/104",
      "2001:db8::/32",
      "--note",
      "office",
    ],
  ));
  assert_eq!(
    added["entries"],
    json!([
      {"cidr":"127.0.0.1/32","note":"existing"},
      {"cidr":"192.0.2.1/32","note":"office"},
      {"cidr":"10.0.0.0/8","note":"office"},
      {"cidr":"2001:db8::/32","note":"office"}
    ])
  );
  let removed = success(run(&url, &["remove", "alpha", "192.0.2.1"]));
  assert_eq!(removed["entries"].as_array().unwrap().len(), 3);
  let before = state.lock().unwrap().writes.len();
  assert!(
    !run(&url, &["remove", "alpha", "198.51.100.1"])
      .status
      .success()
  );
  assert_eq!(state.lock().unwrap().writes.len(), before);
  let cleared = success(run(&url, &["clear", "alpha"]));
  assert_eq!(cleared["entries"], json!([]));
  task.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn lockout_requires_explicit_yes_and_retries_the_same_policy() {
  let (state, url, task) = start().await;
  assert!(!run(&url, &["add", "alpha", "192.0.2.1"]).status.success());
  {
    let mut state = state.lock().unwrap();
    assert!(state.entries.is_empty());
    assert_eq!(state.writes.len(), 1);
    assert_eq!(state.writes[0]["confirmLockout"], false);
    state.writes.clear();
  }
  success(run(&url, &["add", "alpha", "192.0.2.1", "--yes"]));
  let state = state.lock().unwrap();
  assert_eq!(state.writes.len(), 2);
  assert_eq!(state.writes[0]["entries"], state.writes[1]["entries"]);
  assert_eq!(state.writes[0]["confirmLockout"], false);
  assert_eq!(state.writes[1]["confirmLockout"], true);
  task.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn denied_project_is_not_overwritten_even_with_yes() {
  let (state, url, task) = start().await;
  state.lock().unwrap().deny = true;
  let output = run(&url, &["add", "alpha", "192.0.2.1", "--yes"]);
  assert!(!output.status.success());
  assert!(String::from_utf8_lossy(&output.stderr).contains("IP address denied"));
  assert!(state.lock().unwrap().writes.is_empty());
  task.abort();
}
