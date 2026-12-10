use super::{IpAllowlistCommand, ProjectCommand};
use crate::cli::{output, prompt};
use crate::{
  cli::{client, local_config},
  constants::api as api_paths,
};
use anyhow::Result;
use reqwest::Method;
use serde_json::{Value, json};

pub(crate) async fn execute(
  command: ProjectCommand,
  server: &local_config::ResolvedServer,
  json_output: bool,
) -> Result<i32> {
  // A personal token with IP allowlist management may edit project allowlists; the server
  // enforces the grant. Every other project command needs a human session.
  if let ProjectCommand::IpAllowlist(command) = command {
    let api = client::token_or_human_client(server).await?;
    return ip_allowlist(&api, command, json_output).await;
  }
  let api = client::human_client(server).await?;
  match command {
    ProjectCommand::IpAllowlist(_) => unreachable!("handled above"),
    ProjectCommand::Create { name } => {
      let data = api
        .request(
          Method::POST,
          api_paths::projects::COLLECTION,
          Some(json!({"name":name})),
        )
        .await?;
      if json_output {
        output::print_json(&data)?;
      } else {
        output::print_success(&format!(
          "Created project {} ({}).",
          output::string(&data, "name"),
          output::string(&data, "id")
        ));
      }
    }
    ProjectCommand::List => {
      let data = api
        .request(Method::GET, api_paths::projects::COLLECTION, None)
        .await?;
      if json_output {
        output::print_json(&data)?;
      } else {
        let rows = output::array(&data)
          .iter()
          .map(|project| {
            vec![
              output::string(project, "name"),
              output::string(project, "id"),
              output::timestamp(project, "updatedAt"),
            ]
          })
          .collect::<Vec<_>>();
        output::print_table(
          &["NAME", "ID", "UPDATED"],
          &rows,
          "No projects found. Create one with: onekey project create <name>",
          &format!("{} project(s)", rows.len()),
        );
      }
    }
    ProjectCommand::Show { project } => {
      let data = api
        .request(Method::GET, &api_paths::projects::item(&project), None)
        .await?;
      if json_output {
        output::print_json(&data)?;
      } else {
        output::print_fields(&[
          ("Name:", output::string(&data, "name")),
          ("ID:", output::string(&data, "id")),
          ("Created:", output::timestamp(&data, "createdAt")),
          ("Updated:", output::timestamp(&data, "updatedAt")),
        ]);
      }
    }
    ProjectCommand::Rename { project, new_name } => {
      let data = api
        .request(
          Method::PATCH,
          &api_paths::projects::item(&project),
          Some(json!({"name":new_name})),
        )
        .await?;
      if json_output {
        output::print_json(&data)?;
      } else {
        output::print_success(&format!(
          "Renamed project to {} ({}).",
          output::string(&data, "name"),
          output::string(&data, "id")
        ));
      }
    }
    ProjectCommand::Delete { project, yes } => {
      let detail = api
        .request(Method::GET, &api_paths::projects::item(&project), None)
        .await?;
      let name = detail
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(&project);
      let environments = api
        .request(
          Method::GET,
          &api_paths::environments::list(Some(&project)),
          None,
        )
        .await?;
      let count = environments.as_array().map_or(0, Vec::len);
      prompt::confirm(
        &format!("Delete project {name} and its {count} environment(s)?"),
        yes,
      )?;
      let data = api
        .request(Method::DELETE, &api_paths::projects::item(&project), None)
        .await?;
      if json_output {
        output::print_json(&data)?;
      } else {
        output::print_success(&format!("Deleted project {name}."));
        let affected = data.get("affected").unwrap_or(&Value::Null);
        output::print_fields(&[
          (
            "Projects:",
            output::number(affected, "projects").to_string(),
          ),
          (
            "Environments:",
            output::number(affected, "environments").to_string(),
          ),
          ("Secrets:", output::number(affected, "secrets").to_string()),
          ("Tokens:", output::number(affected, "tokens").to_string()),
        ]);
      }
    }
  }
  Ok(0)
}

/// `10.0.0.1` and `10.0.0.1/32` are the same entry; unparsable input is kept as typed so the
/// server reports it.
fn normalize(cidr: &str) -> String {
  crate::modules::ip_allowlist::cidr::Cidr::parse(cidr)
    .map_or_else(|| cidr.trim().to_owned(), |cidr| cidr.to_string())
}

fn print_allowlist(
  data: &Value,
  json_output: bool,
) -> Result<()> {
  if json_output {
    return output::print_json(data);
  }
  let rows = output::array(data.get("entries").unwrap_or(&Value::Null))
    .iter()
    .map(|entry| vec![output::string(entry, "cidr"), output::string(entry, "note")])
    .collect::<Vec<_>>();
  output::print_table(
    &["CIDR", "NOTE"],
    &rows,
    "No IP allowlist: the project accepts requests from any IP.",
    &format!(
      "{} entr{}",
      rows.len(),
      if rows.len() == 1 { "y" } else { "ies" }
    ),
  );
  let allowed = data.get("currentIpAllowed").and_then(Value::as_bool) == Some(true);
  output::print_fields(&[(
    "Your IP:",
    format!(
      "{} ({})",
      output::string(data, "currentIp"),
      if allowed { "allowed" } else { "not allowed" }
    ),
  )]);
  Ok(())
}

async fn ip_allowlist(
  api: &client::ApiClient,
  command: IpAllowlistCommand,
  json_output: bool,
) -> Result<i32> {
  let (project, change, yes) = match command {
    IpAllowlistCommand::List { project } => {
      let data = api
        .request(
          Method::GET,
          &api_paths::projects::ip_allowlist(&project),
          None,
        )
        .await?;
      print_allowlist(&data, json_output)?;
      return Ok(0);
    }
    IpAllowlistCommand::Add {
      project,
      cidrs,
      note,
      yes,
    } => (project, Some((cidrs, Some(note))), yes),
    IpAllowlistCommand::Remove {
      project,
      cidrs,
      yes,
    } => (project, Some((cidrs, None)), yes),
    IpAllowlistCommand::Clear { project } => (project, None, true),
  };
  let path = api_paths::projects::ip_allowlist(&project);
  let current = api.request(Method::GET, &path, None).await?;
  let mut entries: Vec<Value> =
    output::array(current.get("entries").unwrap_or(&Value::Null)).to_vec();
  match change {
    None => entries.clear(),
    Some((cidrs, Some(note))) => {
      for cidr in cidrs {
        let cidr = normalize(&cidr);
        if !entries.iter().any(|e| output::string(e, "cidr") == cidr) {
          entries.push(json!({"cidr":cidr,"note":note}));
        }
      }
    }
    Some((cidrs, None)) => {
      let remove: Vec<String> = cidrs.iter().map(|c| normalize(c)).collect();
      let before = entries.len();
      entries.retain(|e| !remove.contains(&output::string(e, "cidr")));
      if entries.len() == before {
        anyhow::bail!("none of the given addresses are on the list");
      }
    }
  }
  let body = |confirm: bool| json!({"entries":entries,"confirmLockout":confirm});
  let data = match api.request(Method::PUT, &path, Some(body(false))).await {
    Err(error) if client::is_conflict_error(&error) => {
      prompt::confirm(&format!("{error}\nSave anyway?"), yes)?;
      api.request(Method::PUT, &path, Some(body(true))).await?
    }
    other => other?,
  };
  if !json_output {
    output::print_success(&format!("Saved the IP allowlist of {project}."));
  }
  print_allowlist(&data, json_output)?;
  Ok(0)
}
