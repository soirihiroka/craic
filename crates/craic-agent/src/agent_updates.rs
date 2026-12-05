use crate::system::WorkspaceRef;
use crate::system::capabilities::shell::{ShellAccess, ShellCommandSpec, ShellRunRequest};
use semver::Version;
use serde::Deserialize;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderUpdate {
    pub program: &'static str,
    pub label: &'static str,
    pub installed_version: Version,
    pub latest_version: Version,
    update_argument: &'static str,
}

#[derive(Debug)]
pub struct ProviderUpdateCheck {
    pub updates: Vec<ProviderUpdate>,
    pub checked_programs: Vec<&'static str>,
}

#[derive(Clone, Copy)]
struct Provider {
    program: &'static str,
    label: &'static str,
    latest_url: &'static str,
    update_argument: &'static str,
}

const PROVIDERS: [Provider; 4] = [
    Provider {
        program: "codex",
        label: "Codex CLI",
        latest_url: "https://registry.npmjs.org/@openai/codex/latest",
        update_argument: "update",
    },
    Provider {
        program: "grok",
        label: "Grok CLI",
        latest_url: "",
        update_argument: "update",
    },
    Provider {
        program: "opencode",
        label: "OpenCode",
        latest_url: "https://registry.npmjs.org/opencode-ai/latest",
        update_argument: "upgrade",
    },
    Provider {
        program: "agy",
        label: "AGY",
        latest_url: "https://api.github.com/repos/google-antigravity/antigravity-cli/releases/latest",
        update_argument: "update",
    },
];

const CODEX_HOMEBREW_URL: &str = "https://formulae.brew.sh/api/cask/codex.json";
const CODEX_HOMEBREW_MARKER: &str = "craic-codex-install=homebrew";
// Match the Codex executable on this workspace's PATH to its owning caskroom.
// A machine can have a Codex cask installed while using an npm installation.
const FIND_CODEX_HOMEBREW: &str = r#"
craic_find_codex_brew() {
    craic_codex_path=$(command -v codex) || return 1
    craic_brew=${craic_codex_path%/*}/brew
    if [ ! -x "$craic_brew" ]; then
        craic_brew=$(command -v brew) || return 1
    fi
    craic_codex_target=$(realpath "$craic_codex_path") || return 1
    craic_caskroom=$("$craic_brew" --caskroom) || return 1
    craic_caskroom=$(realpath "$craic_caskroom") || return 1
    case "$craic_codex_target" in
        "$craic_caskroom"/codex/*) printf '%s\n' "$craic_brew" ;;
        *) return 1 ;;
    esac
}
"#;

const CODEX_UPDATE_FUNCTIONS: &str = r#"craic_update_codex() {
    if craic_brew=$(craic_find_codex_brew 2>/dev/null); then
        "$craic_brew" upgrade --cask codex
    else
        codex update
    fi
}

craic_offer_codex_daemon_restart() {
    codex app-server daemon restart --help >/dev/null 2>&1 || return 0
    printf '\n%s\n' 'If Codex has trouble reconnecting, run: codex app-server daemon restart'
    if [ ! -t 0 ]; then
        return 0
    fi
    printf '%s\n' 'Restarting the daemon may interrupt active Codex work.'
    printf '%s' 'Restart the Codex daemon now? [y/N] '
    if ! IFS= read -r craic_restart; then
        return 0
    fi
    case "$craic_restart" in
        y|Y|[yY][eE][sS])
            if codex app-server daemon restart; then
                printf '%s\n' 'Codex daemon restarted.'
            else
                printf '%s\n' 'Codex daemon restart failed. See the output above for details.'
            fi
            ;;
    esac
}
"#;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GrokUpdate {
    current_version: String,
    latest_version: String,
    update_available: bool,
    error: Option<String>,
}

/// Check only installed CLIs. This runs on a worker, using the workspace's shell
/// so remote workspaces check their own installations and release channels.
pub fn check_updates(
    shell: Arc<dyn ShellAccess>,
    workspace: WorkspaceRef,
) -> Result<ProviderUpdateCheck, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    runtime.block_on(async {
        let client = reqwest::Client::builder()
            .user_agent("Craic provider update checker")
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|error| error.to_string())?;
        let results = tokio::join!(
            check_provider(&client, shell.as_ref(), &workspace, PROVIDERS[0]),
            check_provider(&client, shell.as_ref(), &workspace, PROVIDERS[1]),
            check_provider(&client, shell.as_ref(), &workspace, PROVIDERS[2]),
            check_provider(&client, shell.as_ref(), &workspace, PROVIDERS[3]),
        );
        let mut updates = Vec::new();
        let mut checked_programs = Vec::new();
        for (provider, result) in PROVIDERS
            .into_iter()
            .zip([results.0, results.1, results.2, results.3])
        {
            match result {
                Ok(update) => {
                    checked_programs.push(provider.program);
                    updates.extend(update);
                }
                Err(error) => log::warn!(
                    "provider update check failed provider={}: {error}",
                    provider.program
                ),
            }
        }
        Ok(ProviderUpdateCheck {
            updates,
            checked_programs,
        })
    })
}

async fn check_provider(
    client: &reqwest::Client,
    shell: &dyn ShellAccess,
    workspace: &WorkspaceRef,
    provider: Provider,
) -> Result<Option<ProviderUpdate>, String> {
    // These are fixed program names; no release metadata is executed as shell code.
    let arguments = if provider.program == "grok" {
        "update --check --json"
    } else {
        "--version"
    };
    let script = format!(
        "command -v {0} >/dev/null 2>&1 || exit 127\nAGY_CLI_DISABLE_AUTO_UPDATE=true {0} {arguments}",
        provider.program,
    );
    let request = if provider.program == "codex" {
        ShellRunRequest::new("check-provider-update", workspace.root.clone(), "sh -s").stdin(
            format!(
                "{FIND_CODEX_HOMEBREW}\nif craic_find_codex_brew >/dev/null 2>&1; then printf '%s\\n' '{CODEX_HOMEBREW_MARKER}'; fi\n{script}"
            ),
        )
    } else {
        ShellRunRequest::new("check-provider-update", workspace.root.clone(), script)
    };
    let output = tokio::time::timeout(Duration::from_secs(20), shell.run_script(request))
        .await
        .map_err(|_| "Version check timed out.".to_string())?
        .map_err(|error| error.to_string())??;
    if output.status_code == Some(127) {
        return Ok(None);
    }
    if !output.status_success(&[0]) {
        return Err(output.failure_message());
    }
    let stdout = output.stdout_text_trimmed();
    let (installed_version, latest_version) = if provider.program == "grok" {
        let status = stdout
            .lines()
            .rev()
            .find_map(|line| serde_json::from_str::<GrokUpdate>(line).ok())
            .ok_or_else(|| "Grok returned no update status.".to_string())?;
        if let Some(error) = status.error {
            return Err(error);
        }
        if !status.update_available {
            return Ok(None);
        }
        (
            parse_version(&status.current_version)?,
            parse_version(&status.latest_version)?,
        )
    } else {
        let installed = stdout
            .split_whitespace()
            .find_map(|word| Version::parse(word.trim_start_matches('v')).ok())
            .ok_or_else(|| "Provider returned no version.".to_string())?;
        let latest_url = if provider.program == "codex"
            && stdout.lines().any(|line| line == CODEX_HOMEBREW_MARKER)
        {
            CODEX_HOMEBREW_URL
        } else {
            provider.latest_url
        };
        let response = client
            .get(latest_url)
            .send()
            .await
            .map_err(|error| error.to_string())?
            .error_for_status()
            .map_err(|error| error.to_string())?
            .text()
            .await
            .map_err(|error| error.to_string())?;
        let metadata: serde_json::Value =
            serde_json::from_str(&response).map_err(|error| error.to_string())?;
        let latest = metadata
            .get("version")
            .or_else(|| metadata.get("tag_name"))
            .and_then(|version| version.as_str())
            .ok_or_else(|| "Release metadata contains no version.".to_string())?;
        (installed, parse_version(latest)?)
    };
    Ok(
        (latest_version > installed_version).then_some(ProviderUpdate {
            program: provider.program,
            label: provider.label,
            installed_version,
            latest_version,
            update_argument: provider.update_argument,
        }),
    )
}

fn parse_version(version: &str) -> Result<Version, String> {
    Version::parse(version.trim().trim_start_matches('v')).map_err(|error| error.to_string())
}

pub fn update_command(
    shell: &dyn ShellAccess,
    workspace: &WorkspaceRef,
    updates: &[ProviderUpdate],
) -> Result<ShellCommandSpec, String> {
    if updates.is_empty() {
        return Err("No provider updates are available.".to_string());
    }
    let mut script = String::from("craic_update_status=0\n");
    if updates.iter().any(|update| update.program == "codex") {
        script.push_str(FIND_CODEX_HOMEBREW);
        script.push_str(CODEX_UPDATE_FUNCTIONS);
    }
    for update in updates {
        let (command, after_update) = if update.program == "codex" {
            (
                "craic_update_codex".to_owned(),
                "\n    craic_offer_codex_daemon_restart",
            )
        } else {
            (format!("{} {}", update.program, update.update_argument), "")
        };
        // Only fixed provider names and subcommands enter this script.
        script.push_str(&format!(
            "printf '\\n%s\\n' 'Updating {0}…'\nif {command}; then\n    printf '%s\\n' '{0} updated.'{after_update}\nelse\n    craic_update_status=1\n    printf '%s\\n' '{0} update failed.'\nfi\n",
            update.label,
        ));
    }
    script.push_str("exit \"$craic_update_status\"\n");
    shell.command(&workspace.root, "sh", &["-c".to_string(), script])
}
