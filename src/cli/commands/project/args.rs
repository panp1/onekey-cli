use clap::Subcommand;

pub(crate) const HELP: &str = "\
Examples:
  onekey project create payment-service
  onekey project list
  onekey project show payment-service
  onekey project rename payment-service payments
  onekey project delete payment-service
  onekey project ip-allowlist add payment-service 10.0.0.0/8 --note office
";
const CREATE_HELP: &str = "\
Examples:
  onekey project create payment-service
";
const LIST_HELP: &str = "\
Examples:
  onekey project list
";
const SHOW_HELP: &str = "\
Examples:
  onekey project show payment-service
";
const RENAME_HELP: &str = "\
Examples:
  onekey project rename payment-service payments
";
const DELETE_HELP: &str = "\
Examples:
  onekey project delete payment-service
  onekey project delete payment-service --yes
";

const IP_ALLOWLIST_HELP: &str = "\
Only requests from listed addresses may use the project (every account, token and runner,
the instance root included). An empty list means no restriction. Project owners manage it here;
the root administrator also sees and edits every list in the web console.

Examples:
  onekey project ip-allowlist list payment-service
  onekey project ip-allowlist add payment-service 10.0.0.0/8 203.0.113.7 --note office
  onekey project ip-allowlist remove payment-service 203.0.113.7
  onekey project ip-allowlist clear payment-service
";
const IP_ALLOWLIST_EXAMPLES: &str = "\
Examples:
  onekey project ip-allowlist list payment-service
  onekey project ip-allowlist add payment-service 10.0.0.0/8 203.0.113.7 --note office
  onekey project ip-allowlist remove payment-service 203.0.113.7
  onekey project ip-allowlist clear payment-service
";

#[derive(Subcommand, Debug)]
pub enum IpAllowlistCommand {
  /// Show the list and whether your current IP passes it.
  #[command(after_help = IP_ALLOWLIST_EXAMPLES)]
  List {
    /// Project ID or name.
    #[arg(value_name = "PROJECT_REF")]
    project: String,
  },
  /// Allow addresses or CIDR networks (IPv4 or IPv6).
  #[command(after_help = IP_ALLOWLIST_EXAMPLES)]
  Add {
    /// Project ID or name.
    #[arg(value_name = "PROJECT_REF")]
    project: String,
    /// Addresses or networks such as 203.0.113.7 or 10.0.0.0/8.
    #[arg(value_name = "CIDR", required = true)]
    cidrs: Vec<String>,
    /// Label stored with the new entries.
    #[arg(long, default_value = "")]
    note: String,
    /// Save even if the list would reject your current IP.
    #[arg(long)]
    yes: bool,
  },
  /// Remove addresses or networks.
  #[command(after_help = IP_ALLOWLIST_EXAMPLES)]
  Remove {
    /// Project ID or name.
    #[arg(value_name = "PROJECT_REF")]
    project: String,
    /// Addresses or networks to remove, as listed.
    #[arg(value_name = "CIDR", required = true)]
    cidrs: Vec<String>,
    /// Save even if the list would reject your current IP.
    #[arg(long)]
    yes: bool,
  },
  /// Remove every entry: the project accepts any IP again.
  #[command(after_help = IP_ALLOWLIST_EXAMPLES)]
  Clear {
    /// Project ID or name.
    #[arg(value_name = "PROJECT_REF")]
    project: String,
  },
}

#[derive(Subcommand, Debug)]
pub enum ProjectCommand {
  /// Create an empty project.
  #[command(after_help = CREATE_HELP)]
  Create {
    /// Project name, unique on the server.
    #[arg(value_name = "PROJECT_NAME")]
    name: String,
  },
  /// List accessible projects.
  #[command(after_help = LIST_HELP)]
  List,
  /// Show project metadata.
  #[command(after_help = SHOW_HELP)]
  Show {
    /// Project ID or name.
    #[arg(value_name = "PROJECT_REF")]
    project: String,
  },
  /// Rename a project.
  #[command(after_help = RENAME_HELP)]
  Rename {
    /// Project ID or name.
    #[arg(value_name = "PROJECT_REF")]
    project: String,
    /// New project name.
    #[arg(value_name = "NEW_PROJECT_NAME")]
    new_name: String,
  },
  /// Delete a project with all its environments, secrets, and tokens.
  ///
  /// Asks for confirmation unless --yes is passed.
  #[command(after_help = DELETE_HELP)]
  Delete {
    /// Project ID or name.
    #[arg(value_name = "PROJECT_REF")]
    project: String,
    /// Skip the confirmation prompt (for automation).
    #[arg(long)]
    yes: bool,
  },
  /// Show or change the project's client IP allowlist (project owners).
  #[command(subcommand, after_help = IP_ALLOWLIST_HELP)]
  IpAllowlist(IpAllowlistCommand),
}
