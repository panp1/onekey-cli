use clap::Args;

pub(crate) const LOGIN_HELP: &str = "\
Examples:
  onekey login
  onekey login --token
  onekey login --no-browser
  printf '%s' \"$TOKEN\" | onekey login --token

On a server behind SSO, `onekey login` opens the browser to approve the sign-in;
`--no-browser` (automatic over SSH) prints the page and asks for the code it shows.
";
pub(crate) const LOGOUT_HELP: &str = "\
A saved sign-in session is ended on the server first, so a copy of it stops working too.
If the server cannot be reached, the local copy is still removed; revoke the session on the
Account page. A saved runner or personal token is revoked in the console, not here.

Examples:
  onekey logout
";

#[derive(Args, Debug)]
pub struct LoginArgs {
  /// Save a runner or personal token instead of signing in with email and password.
  ///
  /// In a terminal, OneKey prompts for the token without echoing it. When
  /// standard input is piped, OneKey reads the token from standard input.
  #[arg(long)]
  pub token: bool,
  /// With SSO, print the sign-in page and read the code it shows instead of opening a
  /// browser. Used automatically over SSH.
  #[arg(long, conflicts_with = "token")]
  pub no_browser: bool,
}
