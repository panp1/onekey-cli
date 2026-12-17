# Changelog

All notable changes to the OneKey CLI are documented in this file.

## 0.7.24 - 2026-12-17

Logout ends the session on the server, and macOS keeps local keys in the keychain, aligned with OneKey Server 0.7.24.

### Security

- `onekey logout` ends the saved sign-in session on the server before removing it locally, so a copy of the token stops working too. If the server cannot be reached within five seconds, the local copy is still removed and the CLI warns that the session stays valid until it expires or is revoked on the Account page. `--json` reports `server_session`. Saved runner and personal tokens are still revoked in the console.
- On macOS the session and offline cache keys live in the login keychain (item **OneKey CLI**) instead of `session-key` and `run-cache-key` beside the data, so a backup, sync folder or archive of `~/.onekey` cannot decrypt the saved session or cache. Existing key files move into the keychain the next time they are read. Keys stay in files on Linux and Windows, when the keychain cannot be written (a locked keychain over SSH), or with `ONEKEY_KEYCHAIN=off`. `onekey client status` shows where the session key is.

### Improvement

- The CLI identifies itself to the server as `onekey-cli/<version>`, so the Account page's **Sign-in sessions** can tell machines apart.

## 0.7.23 - 2026-12-16

The CLI signs in with SSO, aligned with OneKey Server 0.7.23.

### Added

- On a server behind an SSO proxy, `onekey login` opens the console's sign-in page in the browser; after you approve, the browser hands a one-time code back to the CLI on `127.0.0.1`. `--no-browser` (automatic over SSH, or with `ONEKEY_NO_BROWSER`) prints the page address and asks for the code the page shows. Codes work once, within five minutes, and only with this CLI's PKCE verifier.
- Commands that reveal secret values (`secret get --reveal`, `export`) confirm through the same browser approval instead of a password when the session is signed in with SSO.

### Note

- SSO sign-in requires OneKey Server 0.7.23 or later; older servers keep the email and password prompt. If root turned personal tokens off, `dpa_` tokens get `PERSONAL_TOKENS_DISABLED`; sign in with `onekey login` instead.

## 0.7.20 - 2026-12-10

Personal tokens can manage project IP allowlists, aligned with OneKey Server 0.7.20.

### Improvement

- `onekey project ip-allowlist` now works with a personal token (`dpa_`) when its owner has turned on the token's **Manage IP allowlists** permission in the console. The token can change lists only for projects within its scope that its owner owns, cannot clear a list (`clear` is refused; a person must do it) and never touches the global list. Project owners get an email after each change made through a token.

### Note

- Using a personal token for these commands requires OneKey Server 0.7.20 or later. Signed-in sessions work as before.

## 0.7.18 - 2026-12-09

Project IP allowlist commands, aligned with OneKey Server 0.7.18.

### Added

- `onekey project ip-allowlist list|add|remove|clear` manages project client IP allowlists for project owners and root. Supports IPv4, IPv6, CIDR networks, notes, JSON output and explicit `--yes` confirmation when a change would lock out the caller.

### Note

- IP allowlist commands require OneKey Server 0.7.17 or later; 0.7.18 also fixes SQLite backup restoration of these policies. Existing commands remain compatible with earlier servers.

## 0.7.12 - 2026-10-15

Version aligned with OneKey 0.7.12; browser extension 0.2.8 picks login fields on the page.

### Added

- Browser extension 0.2.8: pick username/password inputs directly on a login page, locate configured fields, see automatic/customized status and restore automatic detection. English and Chinese are supported; changes remain a draft until saved. Picking reads no input values and uses existing browser site permissions.

## 0.7.11 - 2026-10-10

Version aligned with OneKey 0.7.11.

### Fixed

- Browser extension 0.2.7: the expected disconnect when the native host ends a subscription no longer logs "Unchecked runtime.lastError: Native host has exited".

## 0.7.10 - 2026-10-10

Version aligned with OneKey 0.7.10.

### Improvement

- Browser extension 0.2.6: icons use the OneKey burgundy ring-key logo. Replace the unpacked folder and refresh the extension to see them.

## 0.7.9 - 2026-10-10

Hardening for `onekey curl`, YAML template typing, browser fill polling and offline name matching.

### Fixed

- `onekey curl` disables default curl configuration, refuses configuration/debug/source-generation options that can expose credentials, and removes `ONEKEY_TOKEN` from its child environment.
- YAML templates preserve escaped marker literals and explicit string tags, and use parser scalar styles for type conversion.
- Browser fill requests remain reachable when many completed results are retained.
- Offline project/group name matching ignores case while IDs stay case-sensitive; reused names no longer retain stale aliases under another spelling.

## 0.7.8 - 2026-10-09

Fixes.

- MCP: every tool returns a JSON object. Strict clients such as Claude Code rejected the whole tool list because the browser tools declared an untyped output schema.
- `.env` import accepts an inline comment after a quoted value (`KEY="value" # note`); the CLI/server parser reported an unterminated quote and the console parser kept the quotes in the value. Text other than a comment after the closing quote is now reported.

## 0.7.7 - 2026-10-09

Case-insensitive project and group names.

- Project and group names in `PROJECT/GROUP` targets are case-insensitive (`StoreFront/Development` means `storefront/development`); project IDs keep their case.

## 0.7.6 - 2026-10-09

YAML templates for `onekey run`.

- `onekey run --template <YAML> -- <COMMAND>` replaces quoted or unquoted `#{{NAME}}#` string-value placeholders with OneKey secrets and delivers escaped YAML to the child's stdin. Supports nested structures and multiple documents, leaves the source unchanged, never creates a rendered file, and refuses missing secrets or invalid templates before starting the child. An unquoted whole-value placeholder becomes an integer or boolean when the secret is exactly a canonical one (`replicas: #{{REPLICAS}}#`); quoted, block and embedded placeholders stay strings.

## 0.7.5 - 2026-10-09

Faster, easier browser login filling.

- Browser extension 0.2.5: requests reach the extension within about a second over a long-lived native port (the 30-second alarm remains a fallback); status reports each browser's last contact and extension version, and requests for an outdated extension are refused with a clear message.
- `onekey browser fill <name> --browser chrome|edge` requests a fill from a terminal and prints only the outcome.
- Username-only steps also accept fields marked `autocomplete="webauthn"`; successful results no longer carry `reason: null`.
- Browser extension 0.2.4 shares account configuration across Chrome and Edge and removes the browser selector. MCP fill tools require the user-selected `browser` (`chrome` or `edge`) per request; legacy account browser fields are ignored for routing. Each browser confirms its own AI filling approval without re-entering account configuration.
- A refused AI fill now reports a fixed reason code (for example `noTab`, `multipleTabs`, `notApproved`, `noPermission`) through MCP; no page text or credentials.
- Browser extension 0.2.2 adds an opt-in, revocable all-HTTPS site access switch in English and Chinese. Browser access remains separate from website/account and AI filling authorization.
- Browser extension 0.2.1 supports English and Simplified Chinese, defaults to English, and saves the language selected in the popup or configuration page.
- The README covers installing, configuring and using the browser extension.

## 0.7.4 - 2026-10-08

Website login filling for automated testing.

- Add visual website/account configuration, per-origin authorization and revocation, JavaScript and multi-step login filling.
- Extend MCP with browser connection discovery, bridge status, synchronous/asynchronous filling, result lookup and cancellation. Credentials never enter MCP responses.
- Add Windows native host registration and Chrome/Edge install/store packages, release assets and update checks.
- AI filling is approved per connection on the extension options page; bindings changed elsewhere are refused.
- Fill checks read the real form action and method, skip invisible fields and need a marked username field on username-only steps.

## 0.7.3 - 2026-10-08

Offline cache lifetime, aligned with OneKey 0.7.3.

### Added

- `run` and `curl` enforce the offline cache lifetime the server issues with each
  fetch. Administrators set it in Settings → Security, separately for password
  sign-in, runner tokens and personal / AI tokens (defaults 1 hour, 1 hour, 15
  minutes; 0 disables fallback; maximum 24 hours). Offline reads never renew it.
- Expired, future-dated, disabled or legacy caches without a lifetime never start
  a child. With fallback disabled no cached copy is kept on disk. Older servers
  remain usable online.

### Fixed

- The installers find the latest release without the rate-limited GitHub API.

## 0.7.2 - 2026-10-02

Version aligned with OneKey 0.7.2; no change in behaviour.

### Changed

- Help and README state that SSO sign-in is not supported yet, and which commands a token
  covers. The help no longer points to the server repository.

### Note

- The CLI follows the OneKey server's version numbers; `onekey --version` prints
  `OneKey CLI v0.7.2`.

## 0.7.1 - 2026-10-02

First standalone release of the lightweight OneKey client, extracted from OneKey 0.7.1.

### Added

- The client commands of OneKey 0.7.1 in a 7 MB binary: `config`, `profile`, `login`, `status`,
  `ls`, `use`, `run`, `curl`, `secret` (including `describe`), `project`, `group`, `token`,
  `init`, `import`, `export`, `cache`, `mcp`, `backup`, `restore` and `update`.
- `onekey --version` prints `OneKey CLI v0.7.1`, so it is clear which edition is installed (the
  full release prints `OneKey Server v… (includes CLI)`).
- One-line installers with checksum verification: `install.sh` for macOS and Linux,
  `install.ps1` for Windows.

### Note

- `onekey server` and `onekey admin` are not part of this CLI. Run the server from the full
  OneKey release (https://github.com/panp1/onekey). Both read the same `~/.onekey` profiles.
