//! Backend routes shared by the HTTP server, OpenAPI, and the CLI.

macro_rules! api_path {
  ($path:literal) => {
    concat!("/api/v1", $path)
  };
}

pub const PREFIX: &str = "/api/";

fn render(
  template: &str,
  parameters: &[(&str, &str)],
) -> String {
  parameters
    .iter()
    .fold(template.to_owned(), |path, (name, value)| {
      path.replace(&format!("{{{name}}}"), value)
    })
}

fn with_query(
  path: &str,
  name: &str,
  value: &str,
) -> String {
  let value: String = url::form_urlencoded::byte_serialize(value.as_bytes()).collect();
  format!("{path}?{name}={value}")
}

pub mod docs {
  pub const UI: &str = "/api/docs";
  pub const OPENAPI: &str = api_path!("/openapi.json");
}

pub mod health {
  pub const ROOT: &str = api_path!("/health");
}

pub mod bootstrap {
  pub const STATUS: &str = api_path!("/bootstrap/status");
  pub const ADMIN: &str = api_path!("/bootstrap/admin");
  pub const RESTORE: &str = api_path!("/bootstrap/restore");
}

pub mod auth {
  pub const LOGIN: &str = api_path!("/auth/login");
  pub const LOGOUT: &str = api_path!("/auth/logout");
  pub const SESSION: &str = api_path!("/auth/session");
  pub const REAUTHENTICATE: &str = api_path!("/auth/reauthenticate");
  pub const CHANGE_PASSWORD: &str = api_path!("/auth/change-password");
  pub const CLI_SSO_APPROVE: &str = api_path!("/auth/cli-sso/approve");
  pub const CLI_SSO_TOKEN: &str = api_path!("/auth/cli-sso/token");
  pub const CLI_SSO_REAUTHENTICATE: &str = api_path!("/auth/cli-sso/reauthenticate");
}

pub mod projects {
  pub const COLLECTION: &str = api_path!("/projects");
  pub const INIT: &str = api_path!("/projects/init");
  pub const ITEM: &str = api_path!("/projects/{project_ref}");
  pub const ENVIRONMENTS: &str = api_path!("/projects/{project_ref}/environments");
  pub const MEMBERS: &str = api_path!("/projects/{project_ref}/members");
  pub const IP_ALLOWLIST: &str = api_path!("/projects/{project_ref}/ip-allowlist");
  pub const RUNTIME: &str = api_path!("/projects/{project_ref}/secrets/runtime");
  pub const MEMBER: &str = api_path!("/projects/{project_ref}/members/{admin_id}");

  pub fn item(project_ref: &str) -> String {
    super::render(ITEM, &[("project_ref", project_ref)])
  }

  pub fn runtime(project_ref: &str) -> String {
    super::render(RUNTIME, &[("project_ref", project_ref)])
  }

  pub fn members(project_ref: &str) -> String {
    super::render(MEMBERS, &[("project_ref", project_ref)])
  }

  pub fn ip_allowlist(project_ref: &str) -> String {
    super::render(IP_ALLOWLIST, &[("project_ref", project_ref)])
  }

  pub fn environments(project_ref: &str) -> String {
    super::render(ENVIRONMENTS, &[("project_ref", project_ref)])
  }
}

pub mod environments {
  pub const COLLECTION: &str = api_path!("/environments");
  pub const RESOLVE: &str = api_path!("/environments/resolve");
  pub const ITEM: &str = api_path!("/environments/{environment_id}");

  pub fn list(project: Option<&str>) -> String {
    project.map_or_else(
      || COLLECTION.to_owned(),
      |project| super::with_query(COLLECTION, "project", project),
    )
  }

  pub fn resolve(reference: &str) -> String {
    super::with_query(RESOLVE, "reference", reference)
  }

  pub fn item(environment_id: &str) -> String {
    super::render(ITEM, &[("environment_id", environment_id)])
  }
}

pub mod secrets {
  pub const COLLECTION: &str = api_path!("/environments/{environment_id}/secrets");
  pub const IMPORT: &str = api_path!("/environments/{environment_id}/secrets/import");
  /// Stateless: parse an uploaded YAML/JSON/TOML file into entries for the console import review.
  pub const PARSE: &str = api_path!("/secrets/parse");
  pub const LAYOUT: &str = api_path!("/environments/{environment_id}/secrets/layout");
  pub const EXPORT: &str = api_path!("/environments/{environment_id}/secrets/export");
  pub const RUNTIME: &str = api_path!("/environments/{environment_id}/secrets/runtime");
  pub const ITEM: &str = api_path!("/environments/{environment_id}/secrets/{key}");
  pub const REVEAL: &str = api_path!("/environments/{environment_id}/secrets/{key}/reveal");
  pub const VERSIONS: &str = api_path!("/environments/{environment_id}/secrets/{key}/versions");
  pub const VERSION_REVEAL: &str =
    api_path!("/environments/{environment_id}/secrets/{key}/versions/{version}/reveal");
  pub const VERSION_RESTORE: &str =
    api_path!("/environments/{environment_id}/secrets/{key}/versions/{version}/restore");
  /// Deleted keys of a group that still have history (a separate path, so a key named "deleted" stays reachable).
  pub const DELETED: &str = api_path!("/environments/{environment_id}/deleted-secrets");

  pub fn collection(environment_id: &str) -> String {
    super::render(COLLECTION, &[("environment_id", environment_id)])
  }

  pub fn import(environment_id: &str) -> String {
    super::render(IMPORT, &[("environment_id", environment_id)])
  }

  pub fn layout(environment_id: &str) -> String {
    super::render(LAYOUT, &[("environment_id", environment_id)])
  }

  pub fn export(environment_id: &str) -> String {
    super::render(EXPORT, &[("environment_id", environment_id)])
  }

  pub fn runtime(environment_id: &str) -> String {
    super::render(RUNTIME, &[("environment_id", environment_id)])
  }

  pub fn item(
    environment_id: &str,
    key: &str,
  ) -> String {
    super::render(ITEM, &[("environment_id", environment_id), ("key", key)])
  }

  pub fn reveal(
    environment_id: &str,
    key: &str,
  ) -> String {
    super::render(REVEAL, &[("environment_id", environment_id), ("key", key)])
  }
}

pub mod tokens {
  pub const COLLECTION: &str = api_path!("/projects/{project_ref}/tokens");
  pub const REVOKE: &str = api_path!("/tokens/{token_id}/revoke");
  pub const ALL: &str = api_path!("/tokens");

  pub fn collection(project_ref: &str) -> String {
    super::render(COLLECTION, &[("project_ref", project_ref)])
  }

  pub fn revoke(token_id: &str) -> String {
    super::render(REVOKE, &[("token_id", token_id)])
  }
}

pub mod audit {
  pub const COLLECTION: &str = api_path!("/audit-events");
}

pub mod instance {
  pub const ROOT: &str = api_path!("/instance");
  pub const PUBLIC_STATUS: &str = api_path!("/status");
}

pub mod settings {
  pub const RUNTIME_CACHE: &str = api_path!("/settings/runtime-cache");
  pub const IP_ALLOWLIST: &str = api_path!("/settings/ip-allowlist");
  pub const IP_ALLOWLIST_PROJECTS: &str = api_path!("/settings/ip-allowlist/projects");
  pub const MAIL: &str = api_path!("/settings/mail");
  pub const MAIL_TEST: &str = api_path!("/settings/mail/test");
  pub const MY_NOTIFICATIONS: &str = api_path!("/account/notifications");
}

pub mod reports {
  pub const ROOT: &str = api_path!("/reports");
}

pub mod users {
  pub const COLLECTION: &str = api_path!("/users");
  pub const ITEM: &str = api_path!("/users/{id}");

  pub fn item(id: &str) -> String {
    super::render(ITEM, &[("id", id)])
  }
}

pub mod service_accounts {
  pub const COLLECTION: &str = api_path!("/service-accounts");
  pub const ITEM: &str = api_path!("/service-accounts/{id}");
  pub const TOKENS: &str = api_path!("/service-accounts/{id}/tokens");
  pub const TOKEN: &str = api_path!("/service-accounts/{id}/tokens/{token_id}");
  pub const REVOKE_TOKEN: &str = api_path!("/service-accounts/{id}/tokens/{token_id}/revoke");
  pub const USER_TOKENS: &str = api_path!("/users/{id}/agent-tokens");

  pub fn item(id: &str) -> String {
    super::render(ITEM, &[("id", id)])
  }

  pub fn tokens(id: &str) -> String {
    super::render(TOKENS, &[("id", id)])
  }

  pub fn revoke_token(
    id: &str,
    token_id: &str,
  ) -> String {
    super::render(REVOKE_TOKEN, &[("id", id), ("token_id", token_id)])
  }
}

pub mod account {
  pub const AGENT_TOKENS: &str = api_path!("/account/agent-tokens");
  pub const AGENT_TOKEN: &str = api_path!("/account/agent-tokens/{token_id}");
  pub const REVOKE_AGENT_TOKEN: &str = api_path!("/account/agent-tokens/{token_id}/revoke");
  pub const SESSIONS: &str = api_path!("/account/sessions");
  pub const REVOKE_SESSION: &str = api_path!("/account/sessions/{id}/revoke");
  pub const AUDIT_EVENTS: &str = api_path!("/account/audit-events");
}

pub mod backups {
  pub const COLLECTION: &str = api_path!("/backups");
  pub const MASTER_KEY: &str = api_path!("/backups/master-key");
  pub const UPLOAD: &str = api_path!("/backups/upload");
  pub const ITEM: &str = api_path!("/backups/{key}");
  pub const RESTORE: &str = api_path!("/backups/{key}/restore");

  pub fn item(key: &str) -> String {
    super::render(ITEM, &[("key", key)])
  }

  pub fn restore(key: &str) -> String {
    super::render(RESTORE, &[("key", key)])
  }
}
