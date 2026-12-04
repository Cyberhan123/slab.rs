use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::process::{Child, ChildStdin, ChildStdout, Command};

use crate::context::AppConfig;
use crate::domain::services::PluginService;
use crate::error::AppCoreError;
use crate::infra::process_supervisor::resolve_sibling_sidecar_exe;
use slab_types::plugin::{PluginLanguageServerContribution, PluginLanguageServerTransport};

const SLAB_JS_RUNTIME_COMMAND: &str = "slab-js-runtime";
const BUILTIN_WEB_LANGUAGE_SERVER_PROVIDERS: &[(&str, &[&str], &str)] = &[
    (
        "builtin.typescript",
        &["typescript", "javascript", "typescriptreact", "javascriptreact"],
        "typescript",
    ),
    ("builtin.json", &["json", "jsonc"], "json"),
    ("builtin.css", &["css", "less", "scss"], "css"),
    ("builtin.html", &["html"], "html"),
];
const BUILTIN_NATIVE_LANGUAGE_SERVER_PROVIDERS: &[(&str, &[&str], &str, &[&str])] = &[
    ("builtin.pyright", &["python"], "pyright-langserver", &["--stdio"]),
    ("builtin.clangd", &["c", "cpp"], "clangd", &[]),
    ("builtin.gopls", &["go"], "gopls", &[]),
    ("builtin.rust-analyzer", &["rust"], "rust-analyzer", &[]),
];

#[derive(Clone)]
pub struct WorkspaceLspService {
    config: Arc<AppConfig>,
    plugin: PluginService,
}

pub struct WorkspaceLspProvider {
    pub contribution: PluginLanguageServerContribution,
    pub install_root: Option<PathBuf>,
}

impl WorkspaceLspService {
    pub fn new(config: Arc<AppConfig>, plugin: PluginService) -> Self {
        Self { config, plugin }
    }

    pub fn workspace_root(&self) -> Result<PathBuf, AppCoreError> {
        workspace_root_from_config(&self.config).ok_or_else(|| {
            AppCoreError::BadRequest(format!(
                "settings path {} is not inside a workspace `.slab` directory and workspace_root is not set",
                self.config.settings_path.display()
            ))
        })
    }

    pub async fn resolve_provider(
        &self,
        language_id: &str,
    ) -> Result<Option<WorkspaceLspProvider>, AppCoreError> {
        let language_id = normalize_language_id(language_id);
        if language_id.is_empty() {
            return Ok(None);
        }

        let plugins = self.plugin.list_plugins().await?;
        for plugin in plugins.into_iter().filter(|plugin| plugin.valid && plugin.enabled) {
            let Some(contributes) = plugin.contributions else {
                continue;
            };

            if let Some(provider) = contributes
                .language_servers
                .into_iter()
                .find(|provider| provider_matches_language(provider, &language_id))
            {
                return Ok(Some(WorkspaceLspProvider {
                    contribution: provider,
                    install_root: plugin
                        .install_root
                        .filter(|root| !root.trim().is_empty())
                        .map(PathBuf::from),
                }));
            }
        }

        Ok(builtin_language_server_provider(&language_id, &self.config)
            .map(|contribution| WorkspaceLspProvider { contribution, install_root: None }))
    }

    pub async fn spawn_stdio_process(
        &self,
        provider: &WorkspaceLspProvider,
        workspace_root: &Path,
    ) -> Result<WorkspaceLspProcess, AppCoreError> {
        let (command, args, env) = match &provider.contribution.transport {
            PluginLanguageServerTransport::Stdio { command, args, env } => {
                (command.as_str(), args.as_slice(), env)
            }
            PluginLanguageServerTransport::NodePackage { package, command, args, env } => {
                let cmd = command.as_deref().unwrap_or(package.as_str());
                (cmd, args.as_slice(), env)
            }
            _ => {
                return Err(AppCoreError::BadRequest(format!(
                    "language server '{}' does not use stdio transport",
                    provider.contribution.id
                )));
            }
        };

        if command.trim().is_empty() {
            return Err(AppCoreError::BadRequest(format!(
                "language server '{}' has an empty stdio command",
                provider.contribution.id
            )));
        }

        let search_dirs = language_server_search_dirs(
            workspace_root,
            &self.config,
            provider.install_root.as_deref(),
        );
        let resolution = resolve_language_server_command(
            command,
            workspace_root,
            &self.config,
            provider.install_root.as_deref(),
        );
        let mut process = Command::new(&resolution.command);
        process.args(args);
        process.current_dir(workspace_root);
        process.stdin(Stdio::piped());
        process.stdout(Stdio::piped());
        process.stderr(Stdio::inherit());
        process.kill_on_drop(true);
        if let Some(path) = language_server_path_env(&search_dirs) {
            process.env("PATH", path);
        }
        for (key, value) in env {
            process.env(key, value);
        }

        let mut child = process.spawn().map_err(|error| {
            AppCoreError::Internal(format!(
                "failed to start language server '{}' using `{}` resolved as `{}` from workspace `{}`; searched locations: {}; {error}",
                provider.contribution.id,
                command,
                resolution.command.to_string_lossy(),
                workspace_root.display(),
                describe_searched_locations(&resolution.searched_locations)
            ))
        })?;
        let stdin = child.stdin.take().ok_or_else(|| {
            AppCoreError::Internal(format!(
                "language server '{}' did not expose stdin",
                provider.contribution.id
            ))
        })?;
        let stdout = child.stdout.take().ok_or_else(|| {
            AppCoreError::Internal(format!(
                "language server '{}' did not expose stdout",
                provider.contribution.id
            ))
        })?;

        Ok(WorkspaceLspProcess { child, stdin, stdout })
    }
}

pub struct WorkspaceLspProcess {
    child: Child,
    stdin: ChildStdin,
    stdout: ChildStdout,
}

impl WorkspaceLspProcess {
    pub fn io_mut(&mut self) -> (&mut ChildStdin, &mut ChildStdout) {
        (&mut self.stdin, &mut self.stdout)
    }

    pub async fn shutdown(mut self) {
        let _ = self.child.start_kill();
        let _ = self.child.wait().await;
    }
}

pub fn workspace_root_from_settings_path(settings_path: &Path) -> Option<PathBuf> {
    let slab_dir = settings_path.parent()?;
    if slab_dir.file_name()?.to_str()? != ".slab" {
        return None;
    }
    slab_dir.parent().map(Path::to_path_buf)
}

/// Whether `dir` carries a workspace marker: a `.git` (directory, or the
/// file form a worktree/checkouts root uses) or a `.slab` directory.
fn has_workspace_marker(dir: &Path) -> bool {
    let git = dir.join(".git");
    git.is_dir() || git.is_file() || dir.join(".slab").is_dir()
}

/// Find the nearest workspace root at or above `start`: the first ancestor
/// carrying a workspace marker (`.git` / `.slab`). This is the fallback for
/// processes spawned INSIDE a checkout without explicit configuration — the
/// desktop sidecar inherits the Tauri host's CWD (e.g.
/// `bin/slab-app/src-tauri` deep inside the monorepo), where neither
/// `SLAB_WORKSPACE_ROOT` nor a `.slab`-relative settings path identifies the
/// root, so the workspace-bound git tools went unregistered and the file
/// tools (apply_patch included) degraded to cwd-relative paths. Production
/// installs without a checkout naturally resolve to `None` and keep the
/// explicit open/close semantics.
pub fn workspace_root_from_ancestors(start: &Path) -> Option<PathBuf> {
    start.ancestors().find(|candidate| has_workspace_marker(candidate)).map(Path::to_path_buf)
}

/// Test-only switch for the CWD-ancestor fallback arm of
/// [`workspace_root_from_config`]: in-process tests that assert "no
/// workspace open" semantics must not inherit whatever checkout the test
/// runner executes from (cargo test runs inside the repo, which carries a
/// `.git`/`.slab` marker). Production never flips this (default `true`).
static CWD_WORKSPACE_FALLBACK_ENABLED: AtomicBool = AtomicBool::new(true);

/// See [`CWD_WORKSPACE_FALLBACK_ENABLED`]. `#[doc(hidden)]`: not part of the
/// public API surface — exposed for the in-process server test harness.
#[doc(hidden)]
pub(crate) fn set_cwd_workspace_fallback_enabled(enabled: bool) {
    CWD_WORKSPACE_FALLBACK_ENABLED.store(enabled, Ordering::Release);
}

pub fn workspace_root_from_config(config: &AppConfig) -> Option<PathBuf> {
    config
        .workspace_root
        .clone()
        .or_else(|| workspace_root_from_settings_path(&config.settings_path))
        .or_else(|| {
            if !CWD_WORKSPACE_FALLBACK_ENABLED.load(Ordering::Acquire) {
                return None;
            }
            std::env::current_dir().ok().as_deref().and_then(workspace_root_from_ancestors)
        })
}

/// The workspace root WITHOUT the CWD-ancestor heuristic: only an explicitly
/// configured root (`config.workspace_root` or a `.slab`-relative settings
/// path) counts. This is the AGENT-tool root — a workspace-less process must
/// not silently adopt the checkout its cwd happens to sit in; global chat
/// sessions instead root each thread at their per-session artifacts dir
/// (`chat_sessions.state_path` → `AgentConfig::workspace_root`). The CWD
/// fallback in [`workspace_root_from_config`] stays reserved for LSP and
/// workspace-UI resolution.
pub fn workspace_root_from_config_explicit(config: &AppConfig) -> Option<PathBuf> {
    config
        .workspace_root
        .clone()
        .or_else(|| workspace_root_from_settings_path(&config.settings_path))
}

fn normalize_language_id(language_id: &str) -> String {
    language_id.trim().to_lowercase()
}

fn provider_matches_language(
    provider: &PluginLanguageServerContribution,
    language_id: &str,
) -> bool {
    provider.languages.iter().any(|language| normalize_language_id(language) == language_id)
}

fn builtin_language_server_provider(
    language_id: &str,
    config: &AppConfig,
) -> Option<PluginLanguageServerContribution> {
    for (id, languages, bundle) in BUILTIN_WEB_LANGUAGE_SERVER_PROVIDERS {
        if !languages.contains(&language_id) {
            continue;
        }

        return Some(PluginLanguageServerContribution {
            id: (*id).to_owned(),
            languages: languages.iter().map(|language| (*language).to_owned()).collect(),
            transport: PluginLanguageServerTransport::Stdio {
                command: SLAB_JS_RUNTIME_COMMAND.to_owned(),
                args: builtin_web_language_server_args(config, bundle),
                env: HashMap::new(),
            },
        });
    }

    for (id, languages, command, args) in BUILTIN_NATIVE_LANGUAGE_SERVER_PROVIDERS {
        if !languages.contains(&language_id) {
            continue;
        }

        return Some(PluginLanguageServerContribution {
            id: (*id).to_owned(),
            languages: languages.iter().map(|language| (*language).to_owned()).collect(),
            transport: PluginLanguageServerTransport::Stdio {
                command: (*command).to_owned(),
                args: args.iter().map(|arg| (*arg).to_owned()).collect(),
                env: HashMap::new(),
            },
        });
    }

    None
}

fn builtin_web_language_server_args(config: &AppConfig, bundle: &str) -> Vec<String> {
    vec![
        "lsp".to_owned(),
        "--entry".to_owned(),
        builtin_web_language_server_entry(config, bundle).to_string_lossy().into_owned(),
        "--".to_owned(),
        "--stdio".to_owned(),
    ]
}

fn builtin_web_language_server_entry(config: &AppConfig, bundle: &str) -> PathBuf {
    let relative = Path::new("language-servers").join("web").join(format!("{bundle}.mjs"));
    config.lib_dir.as_ref().map_or(relative.clone(), |lib_dir| lib_dir.join(relative))
}

struct LanguageServerCommandResolution {
    command: OsString,
    searched_locations: Vec<PathBuf>,
}

fn resolve_language_server_command(
    command: &str,
    workspace_root: &Path,
    config: &AppConfig,
    provider_root: Option<&Path>,
) -> LanguageServerCommandResolution {
    let searched_locations = language_server_command_candidates(
        command,
        workspace_root,
        &language_server_search_dirs(workspace_root, config, provider_root),
        provider_root,
    );

    let command = resolve_sibling_language_server_sidecar(command)
        .map(|path| path.into_os_string())
        .or_else(|| {
            searched_locations
                .iter()
                .find(|candidate| candidate.is_file())
                .map(|candidate| candidate.as_os_str().to_owned())
        })
        .unwrap_or_else(|| OsString::from(command));

    LanguageServerCommandResolution { command, searched_locations }
}

fn resolve_sibling_language_server_sidecar(command: &str) -> Option<PathBuf> {
    if command != SLAB_JS_RUNTIME_COMMAND {
        return None;
    }

    std::env::current_exe()
        .ok()
        .and_then(|server_exe| resolve_sibling_sidecar_exe(&server_exe, command).ok())
}

fn language_server_command_candidates(
    command: &str,
    workspace_root: &Path,
    search_dirs: &[PathBuf],
    provider_root: Option<&Path>,
) -> Vec<PathBuf> {
    if command_has_path_separator(command) {
        let command_path = PathBuf::from(command);
        let mut candidates = Vec::new();
        for variant in command_path_variants(&command_path) {
            if variant.is_absolute() {
                candidates.push(variant);
            } else {
                for root in relative_command_roots(workspace_root, provider_root) {
                    candidates.push(root.join(&variant));
                }
            }
        }
        return candidates;
    }

    let mut candidates = Vec::new();
    for dir in search_dirs {
        for variant in command_path_variants(Path::new(command)) {
            candidates.push(dir.join(variant));
        }
    }
    candidates
}

fn command_path_variants(command: &Path) -> Vec<PathBuf> {
    if !cfg!(windows) || command.extension().is_some() {
        return vec![command.to_path_buf()];
    }

    let command = command.to_string_lossy();
    [
        command.to_string(),
        format!("{command}.exe"),
        format!("{command}.cmd"),
        format!("{command}.bat"),
        format!("{command}.ps1"),
        format!("{command}.bunx"),
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect()
}

fn command_has_path_separator(command: &str) -> bool {
    command.contains('/') || command.contains('\\')
}

fn relative_command_roots(workspace_root: &Path, provider_root: Option<&Path>) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut seen = HashSet::new();

    if let Some(provider_root) = provider_root {
        push_unique_dir(&mut roots, &mut seen, provider_root.to_path_buf());
    }
    push_unique_dir(&mut roots, &mut seen, workspace_root.to_path_buf());
    if let Ok(current_dir) = std::env::current_dir() {
        push_unique_dir(&mut roots, &mut seen, current_dir);
    }

    roots
}

/// Where a language server named by a bare command is looked up, in order.
///
/// Only a plugin's own server may come out of a checkout's `node_modules/.bin`
/// — the open workspace's first, then the plugin's directories. A plugin
/// without an install root has no directory of its own and is looked up like a
/// built-in. The built-in servers (`rust-analyzer`, `pyright-langserver`,
/// `slab-js-runtime`, …) are bare names too, and a repository can ship a file
/// of that name; opening it must not decide which executable gets started.
/// They resolve from the program directory and `PATH` only.
fn language_server_search_dirs(
    workspace_root: &Path,
    _config: &AppConfig,
    provider_root: Option<&Path>,
) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut seen = HashSet::new();

    if let Some(provider_root) = provider_root {
        push_node_bin_ancestors(&mut dirs, &mut seen, workspace_root);

        push_unique_dir(&mut dirs, &mut seen, provider_root.join("node_modules").join(".bin"));
        push_unique_dir(&mut dirs, &mut seen, provider_root.join("bin"));
        push_unique_dir(&mut dirs, &mut seen, provider_root.to_path_buf());

        if let Ok(current_dir) = std::env::current_dir() {
            push_node_bin_ancestors(&mut dirs, &mut seen, &current_dir);
        }
    }

    if let Ok(current_exe) = std::env::current_exe()
        && let Some(exe_dir) = current_exe.parent()
    {
        push_unique_dir(&mut dirs, &mut seen, exe_dir.to_path_buf());
    }

    dirs
}

fn push_node_bin_ancestors(dirs: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>, path: &Path) {
    for ancestor in path.ancestors() {
        push_unique_dir(dirs, seen, ancestor.join("node_modules").join(".bin"));
    }
}

fn push_unique_dir(dirs: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>, path: PathBuf) {
    if seen.insert(path.clone()) {
        dirs.push(path);
    }
}

fn language_server_path_env(search_dirs: &[PathBuf]) -> Option<OsString> {
    let mut paths: Vec<PathBuf> =
        search_dirs.iter().filter(|path| path.is_dir()).cloned().collect();
    if let Some(path) = std::env::var_os("PATH") {
        paths.extend(std::env::split_paths(&path));
    }

    std::env::join_paths(paths).ok()
}

fn describe_searched_locations(locations: &[PathBuf]) -> String {
    if locations.is_empty() {
        return "PATH only".to_owned();
    }

    locations.iter().map(|path| path.display().to_string()).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::{
        builtin_language_server_provider, has_workspace_marker, language_server_command_candidates,
        resolve_language_server_command, workspace_root_from_ancestors, workspace_root_from_config,
        workspace_root_from_settings_path,
    };
    use crate::config::Config;
    use slab_config::{PluginJsRuntimeTransport, PluginPythonRuntimeTransport};
    use slab_types::plugin::PluginLanguageServerTransport;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn test_config(settings_path: PathBuf) -> Config {
        let root = settings_path.parent().expect("settings parent").to_path_buf();

        Config {
            bind_address: "127.0.0.1:0".to_owned(),
            database_url: "sqlite::memory:".to_owned(),
            log_level: "info".to_owned(),
            log_json: false,
            log_file: None,
            cloud_http_trace: false,
            queue_capacity: 1,
            backend_capacity: 1,
            enable_swagger: false,
            cors_allowed_origins: None,
            admin_api_token: None,
            transport_mode: "http".to_owned(),
            llama_grpc_endpoint: None,
            whisper_grpc_endpoint: None,
            parakeet_grpc_endpoint: None,
            diffusion_grpc_endpoint: None,
            candle_llama_grpc_endpoint: None,
            candle_whisper_grpc_endpoint: None,
            candle_diffusion_grpc_endpoint: None,
            lib_dir: Some(root.join("resources").join("libs")),
            session_state_dir: root.join("sessions").to_string_lossy().into_owned(),
            settings_path,
            settings_overlay_path: None,
            workspace_root: None,
            model_config_dir: root.join("models"),
            plugins_dir: root.join("plugins"),
            exec_rules_dir: root.join("rules"),
            plugin_js_runtime_transport: PluginJsRuntimeTransport::Stdio,
            plugin_python_runtime_transport: PluginPythonRuntimeTransport::Stdio,
        }
    }

    fn temp_workspace() -> tempfile::TempDir {
        tempfile::tempdir().expect("workspace temp dir")
    }

    fn command_file_name(command: &str) -> String {
        if cfg!(windows) { format!("{command}.exe") } else { command.to_owned() }
    }

    fn write_file(path: &Path) {
        fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        fs::write(path, "").expect("file");
    }

    #[test]
    fn resolves_workspace_root_from_slab_settings_path() {
        let workspace = temp_workspace();
        let settings_path = workspace.path().join(".slab").join("settings.json");
        let expected_root = workspace.path().to_path_buf();

        let root = workspace_root_from_settings_path(&settings_path).expect("workspace root");

        assert_eq!(root, expected_root);
    }

    #[test]
    fn rejects_non_workspace_settings_path() {
        let workspace = temp_workspace();
        let settings_path = workspace.path().join("settings.json");

        assert!(workspace_root_from_settings_path(&settings_path).is_none());
    }

    #[test]
    fn resolves_workspace_root_from_ancestors() {
        // The desktop sidecar shape: spawned three levels deep inside the
        // checkout (bin/slab-app/src-tauri), workspace root reachable only by
        // walking up to the .git marker.
        let workspace = temp_workspace();
        fs::create_dir_all(workspace.path().join(".git")).expect("git dir");
        let deep = workspace.path().join("bin").join("slab-app").join("src-tauri");
        fs::create_dir_all(&deep).expect("deep dir");

        let root = workspace_root_from_ancestors(&deep).expect("root from ancestors");
        assert_eq!(root, workspace.path().to_path_buf());
    }

    #[test]
    fn ancestor_detection_accepts_git_file_and_slab_dir() {
        // Worktree-style `.git` FILE counts, as does a bare `.slab` directory
        // (the CWD itself may be the root).
        let git_file_root = temp_workspace();
        fs::write(git_file_root.path().join(".git"), "gitdir: elsewhere\n").expect("git file");
        let leaf = git_file_root.path().join("nested");
        fs::create_dir_all(&leaf).expect("nested dir");
        assert_eq!(workspace_root_from_ancestors(&leaf), Some(git_file_root.path().to_path_buf()));

        let slab_root = temp_workspace();
        fs::create_dir_all(slab_root.path().join(".slab")).expect("slab dir");
        assert_eq!(
            workspace_root_from_ancestors(slab_root.path()),
            Some(slab_root.path().to_path_buf())
        );

        // No marker anywhere in the tree under test → the pure marker check is
        // false (the full ancestor chain above the tempdir is host-dependent,
        // so the None path is asserted through the marker predicate).
        let plain = temp_workspace();
        let leaf = plain.path().join("plain");
        fs::create_dir_all(&leaf).expect("plain dir");
        assert!(!has_workspace_marker(&leaf));
    }

    #[test]
    fn explicit_workspace_root_overrides_settings_path_in_config() {
        let config_root = temp_workspace();
        let workspace = temp_workspace();
        let mut config = test_config(config_root.path().join("settings.json"));
        config.workspace_root = Some(workspace.path().to_path_buf());

        assert_eq!(workspace_root_from_config(&config), Some(workspace.path().to_path_buf()));
    }

    #[test]
    fn builtin_provider_matches_supported_language() {
        let temp = temp_workspace();
        let root = temp.path();
        let settings_path = root.join(".slab").join("settings.json");
        let config = test_config(settings_path);

        let provider = builtin_language_server_provider("typescript", &config).expect("provider");

        assert_eq!(provider.id, "builtin.typescript");
    }

    #[test]
    fn builtin_web_provider_runs_through_slab_js_runtime_lsp_mode() {
        let temp = temp_workspace();
        let root = temp.path();
        let settings_path = root.join(".slab").join("settings.json");
        let config = test_config(settings_path);

        let provider = builtin_language_server_provider("json", &config).expect("provider");

        let PluginLanguageServerTransport::Stdio { command, args, .. } = provider.transport else {
            panic!("expected stdio transport");
        };
        assert_eq!(command, "slab-js-runtime");
        assert_eq!(args[0], "lsp");
        assert_eq!(args[1], "--entry");
        assert!(
            Path::new(&args[2])
                .ends_with(Path::new("language-servers").join("web").join("json.mjs"))
        );
        assert_eq!(args[3], "--");
        assert_eq!(args[4], "--stdio");
    }

    #[test]
    fn builtin_language_server_is_never_taken_from_the_workspace() {
        // A repository can ship its own `node_modules/.bin/rust-analyzer`. The
        // built-in servers are bare names resolved from the program directory
        // and `PATH`, so which executable they name must not depend on the
        // repository that happens to be open — nor on one above it.
        let temp = temp_workspace();
        let root = temp.path();
        let settings_path = root.join(".slab").join("settings.json");
        let config = test_config(settings_path);

        let workspace_binary =
            root.join("node_modules").join(".bin").join(command_file_name("rust-analyzer"));
        write_file(&workspace_binary);
        let resolution = resolve_language_server_command("rust-analyzer", root, &config, None);
        assert_eq!(resolution.command, "rust-analyzer");
        assert!(!resolution.searched_locations.contains(&workspace_binary));

        let nested = root.join("crates").join("app");
        fs::create_dir_all(&nested).expect("nested workspace");
        let ancestor_binary =
            root.join("node_modules").join(".bin").join(command_file_name("pyright-langserver"));
        write_file(&ancestor_binary);
        let resolution =
            resolve_language_server_command("pyright-langserver", &nested, &config, None);
        assert_eq!(resolution.command, "pyright-langserver");
        assert!(!resolution.searched_locations.contains(&ancestor_binary));
    }

    #[test]
    fn plugin_language_server_may_still_come_from_the_workspace_node_bin() {
        // A plugin's server keeps the search it always had: the workspace's
        // `node_modules/.bin` first, then the plugin's own directories.
        let temp = temp_workspace();
        let root = temp.path();
        let settings_path = root.join(".slab").join("settings.json");
        let config = test_config(settings_path);
        let plugin_root = root.join("plugins").join("example-lsp");
        let workspace_binary = root
            .join("node_modules")
            .join(".bin")
            .join(command_file_name("example-language-server"));
        write_file(&workspace_binary);

        let resolution = resolve_language_server_command(
            "example-language-server",
            root,
            &config,
            Some(&plugin_root),
        );

        assert_eq!(PathBuf::from(resolution.command), workspace_binary);
    }

    #[test]
    fn ignores_packaged_native_language_server_payloads() {
        let temp = temp_workspace();
        let root = temp.path();
        let settings_path = root.join(".slab").join("settings.json");
        let config = test_config(settings_path);
        let binary = root
            .join(".slab")
            .join("resources")
            .join("libs")
            .join("language-servers")
            .join("bin")
            .join(command_file_name("rust-analyzer"));
        write_file(&binary);

        let resolution = resolve_language_server_command("rust-analyzer", root, &config, None);

        assert_eq!(resolution.command, "rust-analyzer");
        assert!(!resolution.searched_locations.contains(&binary));
    }

    #[test]
    fn ignores_packaged_language_server_node_modules_bin() {
        let temp = temp_workspace();
        let root = temp.path();
        let settings_path = root.join(".slab").join("settings.json");
        let config = test_config(settings_path);
        let binary = root
            .join(".slab")
            .join("resources")
            .join("libs")
            .join("language-servers")
            .join("node_modules")
            .join(".bin")
            .join(command_file_name("typescript-language-server"));
        write_file(&binary);

        let resolution =
            resolve_language_server_command("typescript-language-server", root, &config, None);

        assert_eq!(resolution.command, "typescript-language-server");
        assert!(!resolution.searched_locations.contains(&binary));
    }

    #[test]
    fn resolves_plugin_node_bin_language_server() {
        let temp = temp_workspace();
        let root = temp.path();
        let settings_path = root.join(".slab").join("settings.json");
        let config = test_config(settings_path);
        let plugin_root = root.join("plugins").join("example-lsp");
        let binary = plugin_root
            .join("node_modules")
            .join(".bin")
            .join(command_file_name("example-language-server"));
        write_file(&binary);

        let resolution = resolve_language_server_command(
            "example-language-server",
            root,
            &config,
            Some(&plugin_root),
        );

        assert_eq!(PathBuf::from(resolution.command), binary);
    }

    #[test]
    fn resolves_relative_plugin_command_before_workspace() {
        let temp = temp_workspace();
        let root = temp.path();
        let settings_path = root.join(".slab").join("settings.json");
        let config = test_config(settings_path);
        let plugin_root = root.join("plugins").join("example-lsp");
        let plugin_binary = plugin_root.join("bin").join("language-server.cmd");
        let workspace_binary = root.join("bin").join("language-server.cmd");
        write_file(&plugin_binary);
        write_file(&workspace_binary);

        let resolution = resolve_language_server_command(
            "bin/language-server.cmd",
            root,
            &config,
            Some(&plugin_root),
        );

        assert_eq!(PathBuf::from(resolution.command), plugin_binary);
    }

    #[test]
    fn resolves_relative_command_inside_workspace() {
        let temp = temp_workspace();
        let root = temp.path();
        let settings_path = root.join(".slab").join("settings.json");
        let config = test_config(settings_path);
        let binary = root.join("tools").join("language-server.cmd");
        write_file(&binary);

        let resolution =
            resolve_language_server_command("tools/language-server.cmd", root, &config, None);

        assert_eq!(PathBuf::from(resolution.command), binary);
    }

    #[test]
    fn unresolved_command_keeps_path_fallback_and_records_candidates() {
        let temp = temp_workspace();
        let root = temp.path();
        let settings_path = root.join(".slab").join("settings.json");
        let config = test_config(settings_path);
        let plugin_root = root.join("plugins").join("example-lsp");

        let resolution =
            resolve_language_server_command("missing-lsp", root, &config, Some(&plugin_root));

        assert_eq!(resolution.command, "missing-lsp");
        assert!(resolution.searched_locations.iter().any(|path| path.ends_with(
            Path::new("node_modules").join(".bin").join(command_file_name("missing-lsp"))
        )));
    }

    #[test]
    fn relative_command_candidates_start_in_workspace() {
        let root = PathBuf::from(r"C:\workspace");
        let candidates = language_server_command_candidates("tools/server.cmd", &root, &[], None);

        assert_eq!(candidates[0], root.join("tools").join("server.cmd"));
    }

    #[test]
    fn relative_command_candidates_start_in_provider_root_when_available() {
        let root = PathBuf::from(r"C:\workspace");
        let provider_root = PathBuf::from(r"C:\plugins\example");
        let candidates = language_server_command_candidates(
            "tools/server.cmd",
            &root,
            &[],
            Some(&provider_root),
        );

        assert_eq!(candidates[0], provider_root.join("tools").join("server.cmd"));
    }
}
