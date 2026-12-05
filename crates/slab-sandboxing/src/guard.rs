use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use globset::{Glob, GlobSet, GlobSetBuilder};

use crate::read_only::is_read_only_shell_command;
use crate::{SandboxEnvironment, SandboxError, SandboxPolicy, SandboxedCommand};

/// How far the operating system enforces the filesystem side of the policy for the command
/// about to run. It decides what the lexical guard has to catch itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilesystemEnforcement {
    /// The OS confines the child to the writable roots (bwrap, Landlock, seatbelt, the elevated
    /// Windows sandbox). The guard adds what the policy denies on top of that: protected names,
    /// denied paths and globs.
    OsEnforced,
    /// Nothing but the guard stands between the command and the user's files: the Windows
    /// Job-only path, and macOS with `sandbox-exec` turned off.
    LexicalOnly,
}

/// Check a command the operating system confines to the writable roots.
pub fn validate_command(
    env: &SandboxEnvironment,
    cmd: &SandboxedCommand,
) -> Result<(), SandboxError> {
    validate_command_with(env, cmd, FilesystemEnforcement::OsEnforced)
}

/// Check a command that runs without OS filesystem isolation. The guard is the only barrier
/// there: under `ReadOnly` only a command on the read-only whitelist runs, and under
/// `WorkspaceWrite` the guard also reads the targets of the common file commands.
pub fn validate_command_without_filesystem_isolation(
    env: &SandboxEnvironment,
    cmd: &SandboxedCommand,
) -> Result<(), SandboxError> {
    validate_command_with(env, cmd, FilesystemEnforcement::LexicalOnly)
}

fn validate_command_with(
    env: &SandboxEnvironment,
    cmd: &SandboxedCommand,
    enforcement: FilesystemEnforcement,
) -> Result<(), SandboxError> {
    if matches!(env.policy, SandboxPolicy::DangerFullAccess) {
        return Ok(());
    }

    let cwd = effective_cwd(env, cmd);
    if let Some(cwd) = cwd.as_deref() {
        ensure_cwd_allowed(env, cwd)?;
    }

    let line = command_line(&cmd.argv);
    let command_text = match &line {
        CommandLine::Shell { text, .. } => (*text).to_owned(),
        CommandLine::Program { argv } => argv.join(" "),
    };
    // The network is not read here: whether a command connects is the operating system's to
    // enforce, and a reading of the command line cannot tell a connection from a quoted address.
    ensure_no_namespace_escape(&command_text)?;

    let lexical_only = enforcement == FilesystemEnforcement::LexicalOnly;
    match env.policy {
        SandboxPolicy::ReadOnly => {
            // Where the OS does not keep the command from writing, a list of write-like
            // patterns cannot: `rm -rf src` and `cp a b` match none of them. Only a command
            // that can be shown to read runs.
            if lexical_only
                && !is_read_only_shell_command(&read_only_text(&line, env, cwd.as_deref()))
            {
                return Err(SandboxError::PermissionDenied(format!(
                    "read-only sandbox refused a command that is not known to be read-only: {}",
                    excerpt(&command_text)
                )));
            }
            if is_write_like(&command_text) {
                return Err(SandboxError::PermissionDenied(
                    "read-only sandbox refused a write-like command".to_string(),
                ));
            }
            Ok(())
        }
        SandboxPolicy::WorkspaceWrite => {
            let mut write_targets = extract_write_targets(&command_text);
            if lexical_only {
                let shell = match &line {
                    CommandLine::Shell { shell, .. } => Some(*shell),
                    CommandLine::Program { argv: _ } => None,
                };
                write_targets.extend(file_command_targets(&command_text, shell));
            }

            let allowed_roots = writable_roots(env);
            for target in write_targets {
                ensure_target_allowed(env, &cmd.env, cwd.as_deref(), &target, &allowed_roots)?;
            }
            Ok(())
        }
        SandboxPolicy::DangerFullAccess => Ok(()),
    }
}

/// The shell a command line is written for, which tells a switch from a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShellFamily {
    Posix,
    PowerShell,
    Cmd,
}

/// What the tool asked the sandbox to run.
#[derive(Debug)]
enum CommandLine<'a> {
    /// A shell running this line. The shell tool launches exactly one of `bash -c`,
    /// `powershell -Command` and `cmd /C` around the model's command, which is the last argument.
    Shell { text: &'a str, shell: ShellFamily },
    /// A program with fixed arguments: the agent's own `git` and `cargo` calls.
    Program { argv: &'a [String] },
}

fn command_line(argv: &[String]) -> CommandLine<'_> {
    if let Some((program, args)) = argv.split_first()
        && let Some(command) = args.last()
        && let Some(flag) = args.get(args.len().saturating_sub(2))
    {
        let shell = match program_name(program).as_str() {
            "bash" | "sh" | "zsh" | "dash" | "ksh" if is_short_option(flag, 'c') => {
                Some(ShellFamily::Posix)
            }
            "powershell" | "pwsh" if flag.eq_ignore_ascii_case("-command") || flag == "-c" => {
                Some(ShellFamily::PowerShell)
            }
            "cmd" if flag.eq_ignore_ascii_case("/c") || flag.eq_ignore_ascii_case("/k") => {
                Some(ShellFamily::Cmd)
            }
            _ => None,
        };
        if let Some(shell) = shell {
            return CommandLine::Shell { text: command, shell };
        }
    }
    CommandLine::Program { argv }
}

/// The text the read-only whitelist judges. A shell command line is judged as written. A
/// program launched with fixed arguments is judged on those, except that `git -C <directory>`
/// loses the option when the directory is inside the workspace: the command already runs
/// there, and the whitelist, written for commands a model composes, only admits a relative `-C`.
fn read_only_text(line: &CommandLine<'_>, env: &SandboxEnvironment, cwd: Option<&Path>) -> String {
    match line {
        CommandLine::Shell { text, .. } => (*text).to_owned(),
        CommandLine::Program { argv } => {
            let directory = argv
                .first()
                .filter(|program| is_program(program, "git"))
                .and_then(|_| argv.get(1))
                .filter(|option| *option == "-C")
                .and_then(|_| argv.get(2));
            let inside_workspace = directory.is_some_and(|directory| {
                env.workspace_root
                    .as_deref()
                    .is_some_and(|root| path_is_within(&path_from_token(cwd, directory), root))
            });
            if !inside_workspace {
                return argv.join(" ");
            }
            let mut spelled = vec![argv[0].as_str()];
            spelled.extend(argv[3..].iter().map(String::as_str));
            spelled.join(" ")
        }
    }
}

/// The first 200 characters of a command, for a refusal the model can read.
fn excerpt(command: &str) -> String {
    let mut excerpt: String = command.chars().take(200).collect();
    if excerpt.len() < command.len() {
        excerpt.push('…');
    }
    excerpt
}

fn effective_cwd(env: &SandboxEnvironment, cmd: &SandboxedCommand) -> Option<PathBuf> {
    cmd.cwd.clone().or_else(|| env.workspace_root.clone())
}

fn ensure_cwd_allowed(env: &SandboxEnvironment, cwd: &Path) -> Result<(), SandboxError> {
    if let Some(workspace_root) = &env.workspace_root
        && path_is_within(cwd, workspace_root)
    {
        return Ok(());
    }

    for readable_root in &env.permissions.readable_roots {
        if path_is_within(cwd, readable_root) {
            return Ok(());
        }
    }

    Err(SandboxError::PermissionDenied(format!(
        "sandbox cwd is outside readable roots: {}",
        cwd.display()
    )))
}

fn writable_roots(env: &SandboxEnvironment) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(workspace_root) = &env.workspace_root {
        roots.push(workspace_root.clone());
    }
    roots.extend(env.permissions.writable_roots.iter().cloned());
    roots.push(std::env::temp_dir());
    roots
}

fn ensure_target_allowed(
    env: &SandboxEnvironment,
    cmd_env: &HashMap<String, String>,
    cwd: Option<&Path>,
    target: &str,
    allowed_roots: &[PathBuf],
) -> Result<(), SandboxError> {
    if target.trim().is_empty() {
        return Ok(());
    }

    let expanded = expand_environment(target, cmd_env);
    if is_discard_sink(&expanded) {
        // `/dev/null` (and its Windows/PowerShell spellings) is a data sink,
        // not a file write — refusing it broke the most common shell idiom
        // (`2>/dev/null`) with a message about "C:\dev\null" the model could
        // not act on. MSYS/bash maps it to the null device itself.
        return Ok(());
    }
    ensure_no_path_namespace_escape(&expanded)?;

    let path = path_from_token(cwd, &expanded);
    ensure_not_protected(env, &path)?;
    ensure_not_denied_by_glob(env, &path)?;

    if allowed_roots.iter().any(|root| path_is_within(&path, root)) {
        return Ok(());
    }

    Err(SandboxError::PermissionDenied(format!(
        "write target is outside sandbox writable roots: {}",
        path.display()
    )))
}

fn ensure_no_namespace_escape(command: &str) -> Result<(), SandboxError> {
    let lower = command.to_ascii_lowercase();
    if lower.contains("start-process") && (lower.contains("http://") || lower.contains("https://"))
    {
        return Err(SandboxError::PermissionDenied(
            "refused GUI URL launch from sandbox".to_string(),
        ));
    }

    for token in ["\\\\?\\", "\\\\.\\physicaldrive", "\\\\.\\pipe\\", "globalroot"] {
        if lower.contains(token) {
            return Err(SandboxError::PermissionDenied(format!(
                "refused Windows namespace escape: {token}"
            )));
        }
    }

    Ok(())
}

fn ensure_no_path_namespace_escape(path: &str) -> Result<(), SandboxError> {
    let lower = path.to_ascii_lowercase();
    if lower.starts_with("\\\\") || lower.starts_with("//") {
        return Err(SandboxError::PermissionDenied(format!("refused UNC path: {path}")));
    }
    if lower.starts_with("\\\\?\\") || lower.starts_with("\\\\.\\") {
        return Err(SandboxError::PermissionDenied(format!("refused Windows device path: {path}")));
    }
    if has_alternate_data_stream(path) {
        return Err(SandboxError::PermissionDenied(format!(
            "refused alternate data stream path: {path}"
        )));
    }
    Ok(())
}

fn ensure_not_protected(env: &SandboxEnvironment, path: &Path) -> Result<(), SandboxError> {
    for component in path.components() {
        let name = match component {
            Component::Normal(name) => name.to_string_lossy(),
            Component::Prefix(_)
            | Component::RootDir
            | Component::CurDir
            | Component::ParentDir => {
                continue;
            }
        };
        if env
            .permissions
            .protected_path_names
            .iter()
            .any(|protected| protected.eq_ignore_ascii_case(&name))
        {
            return Err(SandboxError::PermissionDenied(format!(
                "write target is protected: {}",
                path.display()
            )));
        }
    }
    Ok(())
}

fn ensure_not_denied_by_glob(env: &SandboxEnvironment, path: &Path) -> Result<(), SandboxError> {
    if env.permissions.denied_paths.iter().any(|denied| path_is_within(path, denied)) {
        return Err(SandboxError::PermissionDenied(format!(
            "path is denied by sandbox policy: {}",
            path.display()
        )));
    }

    let Some(globs) = build_glob_set(&env.permissions.denied_globs) else {
        return Ok(());
    };
    if globs.is_match(path) {
        return Err(SandboxError::PermissionDenied(format!(
            "path is denied by sandbox glob: {}",
            path.display()
        )));
    }
    Ok(())
}

fn build_glob_set(patterns: &[String]) -> Option<GlobSet> {
    if patterns.is_empty() {
        return None;
    }
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        if let Ok(glob) = Glob::new(pattern) {
            builder.add(glob);
        }
    }
    builder.build().ok()
}

fn is_write_like(command: &str) -> bool {
    if !extract_write_targets(command).is_empty() {
        return true;
    }
    let lower = command.to_ascii_lowercase();
    [
        "set-content",
        "writeallbytes",
        "new-item",
        "mkdir",
        " rmdir ",
        " del ",
        " move ",
        " ren ",
        "open(",
        "createfile",
    ]
    .iter()
    .any(|pattern| lower.contains(pattern))
}

fn extract_write_targets(command: &str) -> Vec<String> {
    let mut targets = redirection_targets(command);
    let tokens = tokenize(command);
    for (index, token) in tokens.iter().enumerate() {
        let lower = token.to_ascii_lowercase();
        if matches!(lower.as_str(), "-literalpath" | "-path")
            && let Some(next) = tokens.get(index + 1)
        {
            targets.push(next.clone());
        }
        if matches!(lower.as_str(), "del" | "erase" | "mkdir" | "rmdir" | "rd")
            && let Some(next) = first_non_switch(&tokens[index + 1..])
        {
            targets.push(next.to_string());
        }
        if matches!(lower.as_str(), "ren" | "rename" | "move")
            && let Some(next) = tokens.get(index + 2)
        {
            targets.push(next.clone());
        }
    }
    if git_creates_repository_in_cwd(&tokens) {
        targets.push(".git".to_string());
    }
    targets.extend(quoted_call_targets(command, "writeallbytes"));
    targets.extend(quoted_call_targets(command, "open"));
    targets
        .into_iter()
        .map(|target| clean_path_token(&target))
        .filter(|target| !target.is_empty())
        .collect()
}

fn first_non_switch(tokens: &[String]) -> Option<&str> {
    tokens
        .iter()
        .find(|token| !token.starts_with('/') && !token.starts_with('-'))
        .map(String::as_str)
}

/// `git` options that take their value as the next argument.
const GIT_OPTIONS_WITH_VALUE: [&str; 12] = [
    "-b",
    "-c",
    "-C",
    "--config-env",
    "--exec-path",
    "--git-dir",
    "--initial-branch",
    "--namespace",
    "--separate-git-dir",
    "--super-prefix",
    "--template",
    "--work-tree",
];

/// Whether the command runs `git init` for the working directory, or clones a repository into it:
/// both create the repository's `.git` right there. The options in front of the subcommand are
/// skipped, and so are the ones after `init`; the first argument that is left is the directory.
fn git_creates_repository_in_cwd(tokens: &[String]) -> bool {
    // A quoted command line (`-Command "git init"`) arrives as a single token; look inside it too.
    let tokens: Vec<&str> = tokens.iter().flat_map(|token| token.split_whitespace()).collect();
    let Some(start) = tokens.iter().position(|token| is_program(token, "git")) else {
        return false;
    };
    let arguments = &tokens[start + 1..];
    let mut index = 0;
    let subcommand = loop {
        let Some(token) = arguments.get(index) else {
            return false;
        };
        if is_option_with_value(token) {
            index += 2;
            continue;
        }
        if token.starts_with('-') {
            index += 1;
            continue;
        }
        break token.to_ascii_lowercase();
    };
    match subcommand.as_str() {
        "init" => {
            index += 1;
            loop {
                match arguments.get(index) {
                    None => return true,
                    Some(dir) if *dir == "." => return true,
                    Some(option) if is_option_with_value(option) => index += 2,
                    Some(option) if option.starts_with('-') => index += 1,
                    Some(_) => return false,
                }
            }
        }
        "clone" => arguments.last().is_some_and(|dir| *dir == "."),
        _ => false,
    }
}

fn is_option_with_value(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    GIT_OPTIONS_WITH_VALUE.contains(&lower.as_str())
}

/// How a command word names its program: lower-cased, without a path or `.exe`, and without the
/// characters a shell puts in front of one (`&`, `(`, `{`, `$`).
fn program_name(word: &str) -> String {
    let word = word.trim_start_matches(['&', '(', '{', '$', '@']).trim_matches(['"', '\'']);
    let lower = word.to_ascii_lowercase();
    let file = lower.rsplit(['\\', '/']).next().unwrap_or(&lower);
    file.strip_suffix(".exe").unwrap_or(file).to_owned()
}

/// Whether `token` names the program `name`: bare, with `.exe`, or as a path ending in either.
fn is_program(token: &str, name: &str) -> bool {
    program_name(token) == name
}

/// Whether `option` is a short option (`-c`, `-lc`) ending in the letter `letter`.
fn is_short_option(option: &str, letter: char) -> bool {
    option.len() > 1
        && option.starts_with('-')
        && !option.starts_with("--")
        && option.ends_with(letter)
}

/// The files the common file-management commands write to.
///
/// Each command of the line is read on its own — `|`, `&`, `;` and a line break end one — and
/// so is the line a nested launcher runs (`cmd /c …`, `bash -c …`). The first word names the
/// command, the words after it are its options and operands, and what it writes follows from
/// its name: copy and move write to their destination; the removing commands, `mkdir`, `touch`,
/// `tee` and `truncate` to every operand; `dd` to `of=`; `sed` to its operands when it runs in
/// place. A command that computes its targets — an interpreter, a build tool, `git` with a work
/// tree of its own — is not read at all. That is the known gap of a lexical guard.
fn file_command_targets(command: &str, shell: Option<ShellFamily>) -> Vec<String> {
    let mut targets = Vec::new();
    scan_commands(command, shell, 0, &mut targets);
    targets
}

/// How deep a command line may nest launchers before the scan stops.
const MAX_LAUNCHER_NESTING: usize = 4;

/// Commands that only run another one, with their own options in front of it.
const RUNNING_PREFIXES: [&str; 8] =
    ["sudo", "env", "xargs", "command", "exec", "time", "nohup", "builtin"];

fn scan_commands(line: &str, shell: Option<ShellFamily>, depth: usize, targets: &mut Vec<String>) {
    for statement in statements(line) {
        let words = tokenize(statement);
        let Some((program, arguments)) = words.split_first() else {
            continue;
        };
        let name = program_name(program);
        if depth < MAX_LAUNCHER_NESTING
            && let Some((inner_shell, inner)) = launched_line(&name, arguments)
        {
            scan_commands(&inner, Some(inner_shell), depth + 1, targets);
            continue;
        }

        let mut name = name;
        let mut args: Vec<&str> = arguments.iter().map(String::as_str).collect();
        while RUNNING_PREFIXES.contains(&name.as_str()) {
            while args.first().is_some_and(|arg| arg.starts_with('-') || arg.contains('=')) {
                args.remove(0);
            }
            let Some((next, rest)) = args.split_first() else {
                break;
            };
            name = program_name(next);
            args = rest.to_vec();
        }
        file_command(&name, &args, shell, targets);
    }
}

/// Splits a command line into its commands: a pipe, a list separator and a line break end one in
/// every shell the tool launches. Text in quotes is left alone.
fn statements(command: &str) -> Vec<&str> {
    let mut statements = Vec::new();
    let mut start = 0;
    let mut quote = None;
    for (index, byte) in command.bytes().enumerate() {
        let character = byte as char;
        if quote == Some(character) {
            quote = None;
        } else if quote.is_none() && matches!(character, '"' | '\'') {
            quote = Some(character);
        } else if quote.is_none() && matches!(character, '|' | '&' | ';' | '\n' | '\r') {
            statements.push(&command[start..index]);
            start = index + 1;
        }
    }
    statements.push(&command[start..]);
    statements
}

/// The line a launcher in a command line runs — the rest of it after `cmd /c`,
/// `powershell -Command` or `bash -c` — and the shell that reads it.
fn launched_line(name: &str, args: &[String]) -> Option<(ShellFamily, String)> {
    let (shell, takes_line): (ShellFamily, fn(&str) -> bool) = match name {
        "cmd" => (ShellFamily::Cmd, |arg: &str| {
            arg.eq_ignore_ascii_case("/c") || arg.eq_ignore_ascii_case("/k")
        }),
        "powershell" | "pwsh" => {
            (ShellFamily::PowerShell, |arg: &str| arg.eq_ignore_ascii_case("-command"))
        }
        "bash" | "sh" | "zsh" | "dash" | "ksh" => {
            (ShellFamily::Posix, |arg: &str| is_short_option(arg, 'c'))
        }
        _ => return None,
    };
    let position = args.iter().position(|arg| takes_line(arg))?;
    Some((shell, args[position + 1..].join(" ")))
}

/// Adds what one command writes to `targets`. `shell` is the shell its line is written for;
/// cmd spells its switches with a `/`, and PowerShell reads its arguments its own way.
fn file_command(name: &str, args: &[&str], shell: Option<ShellFamily>, targets: &mut Vec<String>) {
    if shell == Some(ShellFamily::PowerShell) {
        powershell_file_command(name, args, targets);
        return;
    }
    let switches = shell == Some(ShellFamily::Cmd);
    let operands = |short: &str, long: &[&str]| -> Vec<String> {
        operands(args, switches, short, long).into_iter().map(ToOwned::to_owned).collect()
    };
    match name {
        "cp" | "mv" | "copy" | "move" => match destination(args) {
            Some(destination) => targets.push(destination),
            None => {
                // The last operand is where the others are copied or moved to; one operand
                // alone names the source, and the destination is the working directory.
                let given = operands("tS", &["target-directory", "suffix", "context"]);
                if let [.., last] = given.as_slice()
                    && given.len() >= 2
                {
                    targets.push(last.clone());
                }
            }
        },
        "rm" | "rmdir" | "rd" | "del" | "erase" | "mkdir" | "ren" | "rename" => {
            targets.extend(operands("", &[]));
        }
        "touch" => targets.extend(operands("drt", &["date", "reference", "time"])),
        "tee" => targets.extend(operands("", &[])),
        "truncate" => targets.extend(operands("sro", &["size", "reference", "io-blocks"])),
        "sed" => {
            if args.iter().any(|arg| in_place(arg)) {
                targets.extend(operands("efl", &["expression", "file", "line-length"]));
            }
        }
        "dd" => targets
            .extend(args.iter().filter_map(|arg| arg.strip_prefix("of=").map(ToOwned::to_owned))),
        _ => {}
    }
}

/// The operands of a command: its arguments once the options, and the values of the options
/// that take one, are taken out. `--` ends the options.
fn operands<'a>(args: &[&'a str], switches: bool, short: &str, long: &[&str]) -> Vec<&'a str> {
    let mut operands = Vec::new();
    let mut args = args.iter().copied();
    let mut options_ended = false;
    while let Some(arg) = args.next() {
        if options_ended || !(arg.starts_with('-') || (switches && arg.starts_with('/'))) {
            operands.push(arg);
        } else if arg == "--" {
            options_ended = true;
        } else if takes_value(arg, short, long) {
            args.next();
        }
    }
    operands
}

/// Whether a POSIX option takes its value as the next argument: a long option by name, or a
/// short cluster whose last letter takes one (`cp -rt DIR`).
fn takes_value(option: &str, short: &str, long: &[&str]) -> bool {
    if let Some(name) = option.strip_prefix("--") {
        return long.contains(&name.split('=').next().unwrap_or(name));
    }
    option
        .strip_prefix('-')
        .filter(|cluster| !cluster.contains('='))
        .and_then(|cluster| cluster.chars().next_back())
        .is_some_and(|letter| short.contains(letter))
}

/// Where a copy or move writes: the value of `-t`, `--target-directory` or `-Destination`,
/// spelled separately or with `=`.
fn destination(args: &[&str]) -> Option<String> {
    for (index, arg) in args.iter().copied().enumerate() {
        for prefix in ["--target-directory=", "-destination="] {
            if arg.to_ascii_lowercase().starts_with(prefix) {
                return Some(arg[prefix.len()..].to_owned());
            }
        }
        let names = arg == "--target-directory"
            || arg.to_ascii_lowercase().starts_with("-dest")
            || is_short_option(arg, 't');
        if names && let Some(value) = args.get(index + 1) {
            return Some((*value).to_owned());
        }
    }
    None
}

/// Whether a `sed` option rewrites its input files: `-i`, `-i.bak`, `--in-place`, or a short
/// cluster that carries the `i`.
fn in_place(option: &str) -> bool {
    if let Some(long) = option.strip_prefix("--") {
        return long.starts_with("in-place");
    }
    option.strip_prefix('-').is_some_and(|cluster| cluster.contains('i'))
}

/// PowerShell parameters whose value is something else than a path: content, an encoding, a
/// filter. The ones that name a path — `path`, `literalpath`, `filepath`, and a command's
/// `destination` or `newname` — are given per command. A parameter may be spelled out as far as
/// it stays unambiguous, so they all match by prefix.
const POWERSHELL_VALUE_PARAMETERS: &[&str] = &[
    "value",
    "inputobject",
    "encoding",
    "filter",
    "include",
    "exclude",
    "credential",
    "stream",
    "width",
    "itemtype",
    "name",
    "variable",
];

/// Whether `argument` — a PowerShell parameter without its dash — spells the start of `name`.
fn spells(argument: &str, name: &str) -> bool {
    !argument.is_empty() && name.starts_with(argument)
}

/// The value of a PowerShell parameter in `args`, given separately or attached with a `:`.
fn powershell_value(args: &[&str], name: &str) -> Option<String> {
    args.iter().enumerate().find_map(|(index, arg)| {
        let parameter = arg.strip_prefix('-').filter(|_| arg.len() >= 2)?.to_ascii_lowercase();
        if let Some((spelled, value)) = parameter.split_once(':') {
            return spells(spelled, name).then(|| value.to_owned());
        }
        if !spells(&parameter, name) {
            return None;
        }
        args.get(index + 1).map(|value| (*value).to_owned())
    })
}

/// The paths a PowerShell command is given by name, and its positional arguments.
fn powershell_arguments(args: &[&str], path_parameters: &[&str]) -> (Vec<String>, Vec<String>) {
    let mut paths = Vec::new();
    let mut positional = Vec::new();
    let mut index = 0;
    while let Some(arg) = args.get(index) {
        index += 1;
        let Some(parameter) = arg.strip_prefix('-').filter(|_| arg.len() >= 2) else {
            positional.extend(list(arg).map(ToOwned::to_owned));
            continue;
        };
        let parameter = parameter.to_ascii_lowercase();
        let mut skips_value = false;
        if let Some((spelled, value)) = parameter.split_once(':') {
            if path_parameters.iter().any(|name| spells(spelled, name)) {
                paths.extend(list(value).map(ToOwned::to_owned));
            }
        } else if path_parameters.iter().any(|name| spells(&parameter, name)) {
            if let Some(value) = args.get(index) {
                paths.extend(list(value).map(ToOwned::to_owned));
                skips_value = true;
            }
        } else if POWERSHELL_VALUE_PARAMETERS.iter().any(|name| spells(&parameter, name)) {
            // A value that looks like a parameter is one: the content is a positional argument.
            skips_value = args.get(index).is_some_and(|value| !value.starts_with('-'));
        }
        if skips_value {
            index += 1;
        }
    }
    (paths, positional)
}

/// The elements of a comma-separated PowerShell list.
fn list(argument: &str) -> impl Iterator<Item = &str> {
    argument.split(',').filter(|element| !element.is_empty())
}

/// Adds what one PowerShell command writes to `targets`.
fn powershell_file_command(name: &str, args: &[&str], targets: &mut Vec<String>) {
    match name {
        "cp" | "mv" | "copy" | "move" | "mi" | "copy-item" | "move-item" => {
            let (paths, positional) = powershell_arguments(args, &["path", "literalpath"]);
            targets.extend(paths.clone());
            match powershell_value(args, "destination") {
                Some(destination) => targets.push(destination),
                // The destination is the positional argument after the source — or the first
                // one when the source was given to `-Path`.
                None => {
                    let after_source = usize::from(paths.is_empty());
                    if let Some(destination) = positional.get(after_source) {
                        targets.push(destination.clone());
                    }
                }
            }
        }
        "rm" | "rmdir" | "del" | "erase" | "ri" | "remove-item" => {
            let (paths, positional) = powershell_arguments(args, &["path", "literalpath"]);
            targets.extend(paths);
            targets.extend(positional);
        }
        "ren" | "rni" | "rename-item" => {
            let (paths, positional) =
                powershell_arguments(args, &["path", "literalpath", "newname"]);
            targets.extend(paths);
            targets.extend(positional);
        }
        "mkdir" | "md" | "ni" | "new-item" | "sc" | "set-content" | "ac" | "add-content"
        | "clc" | "clear-content" | "out-file" => {
            let (paths, positional) =
                powershell_arguments(args, &["path", "literalpath", "filepath"]);
            targets.extend(paths.iter().cloned());
            // Without a named path the first positional argument is the file; what follows is
            // the content.
            if paths.is_empty()
                && let Some(file) = positional.first()
            {
                targets.push(file.clone());
            }
        }
        "tee" | "tee-object" => targets.extend(powershell_arguments(args, &["filepath"]).0),
        _ => {}
    }
}

fn redirection_targets(command: &str) -> Vec<String> {
    let mut targets = Vec::new();
    let bytes = command.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'>' {
            index += 1;
            continue;
        }
        index += 1;
        if index < bytes.len() && bytes[index] == b'>' {
            index += 1;
        }
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        let start = index;
        let mut quote = None;
        while index < bytes.len() {
            let ch = bytes[index] as char;
            if quote == Some(ch) {
                quote = None;
                index += 1;
                continue;
            }
            if quote.is_none() && matches!(ch, '"' | '\'') {
                quote = Some(ch);
                index += 1;
                continue;
            }
            if quote.is_none() && (ch.is_ascii_whitespace() || matches!(ch, '&' | '|')) {
                break;
            }
            index += 1;
        }
        targets.push(command[start..index].to_string());
    }
    targets
}

fn quoted_call_targets(command: &str, function_name: &str) -> Vec<String> {
    let mut targets = Vec::new();
    let lower = command.to_ascii_lowercase();
    let mut search_from = 0;
    while let Some(found) = lower[search_from..].find(function_name) {
        let start = search_from + found + function_name.len();
        let Some(open_paren) = command[start..].find('(').map(|offset| start + offset) else {
            break;
        };
        let rest = &command[open_paren + 1..];
        let Some(quote_offset) = rest.find(['\'', '"']) else {
            break;
        };
        let quote_index = open_paren + 1 + quote_offset;
        let quote = command.as_bytes()[quote_index] as char;
        let value_start = quote_index + 1;
        let Some(value_end_offset) = command[value_start..].find(quote) else {
            break;
        };
        let value_end = value_start + value_end_offset;
        targets.push(command[value_start..value_end].to_string());
        search_from = value_end + 1;
    }
    targets
}

fn tokenize(command: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    for ch in command.chars() {
        if quote == Some(ch) {
            quote = None;
            continue;
        }
        if quote.is_none() && matches!(ch, '"' | '\'') {
            quote = Some(ch);
            continue;
        }
        if quote.is_none() && (ch.is_ascii_whitespace() || matches!(ch, '&' | '|')) {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
            continue;
        }
        current.push(ch);
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

/// Whether a redirection target is a discard sink rather than a file:
/// `/dev/null` (POSIX, incl. `\\dev\\null` and a bare `dev/null`), the
/// Windows null device `NUL`, and PowerShell's `$null`.
fn is_discard_sink(target: &str) -> bool {
    let target = target.trim().trim_matches('"').trim_matches('\'');
    let target = target.trim_start_matches('\\').to_ascii_lowercase();
    matches!(target.as_str(), "/dev/null" | "dev/null" | "nul" | "$null")
}

fn path_from_token(cwd: Option<&Path>, token: &str) -> PathBuf {
    let raw = PathBuf::from(token);
    if raw.is_absolute() {
        return raw;
    }
    cwd.map(|cwd| cwd.join(raw.clone())).unwrap_or(raw)
}

fn clean_path_token(token: &str) -> String {
    token
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim_end_matches(',')
        .trim_end_matches(')')
        .to_string()
}

/// The variables a shell expands in a target before the command sees it, looked up in the
/// environment the command runs with: `$NAME`, `${NAME}`, `%NAME%`, PowerShell's `$env:NAME`,
/// and a leading `~` for the home directory. A variable that is not set stays as written.
fn expand_environment(token: &str, cmd_env: &HashMap<String, String>) -> String {
    if let Some(rest) = token.strip_prefix('~')
        && (rest.is_empty() || rest.starts_with(['/', '\\']))
        && let Some(home) = variable("HOME", cmd_env).or_else(|| variable("USERPROFILE", cmd_env))
    {
        return format!("{home}{rest}");
    }

    let mut expanded = String::with_capacity(token.len());
    let mut rest = token;
    while let Some(position) = rest.find(['$', '%']) {
        let (before, from) = rest.split_at(position);
        expanded.push_str(before);
        let found = match from.as_bytes()[0] {
            b'$' => dollar_variable(from, cmd_env),
            _ => percent_variable(from, cmd_env),
        };
        match found {
            Some((value, length)) => {
                expanded.push_str(&value);
                rest = &from[length..];
            }
            None => {
                expanded.push_str(&from[..1]);
                rest = &from[1..];
            }
        }
    }
    expanded.push_str(rest);
    expanded
}

/// The value of an environment variable: what the command sets over what it inherits. A name
/// spelled PowerShell's way (`env:NAME`) is the same variable.
fn variable(name: &str, cmd_env: &HashMap<String, String>) -> Option<String> {
    let name = match name.get(..4) {
        Some(prefix) if prefix.eq_ignore_ascii_case("env:") => &name[4..],
        _ => name,
    };
    cmd_env
        .get(name)
        .cloned()
        .or_else(|| std::env::var_os(name).map(|value| value.to_string_lossy().into_owned()))
}

/// The leading letters, digits and underscores of `text`.
fn identifier(text: &str) -> &str {
    let length =
        text.bytes().take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_').count();
    &text[..length]
}

/// The variable a `$` spells at the start of `text`, and how many bytes of `text` it takes:
/// `$NAME`, `${NAME}` or `$env:NAME`.
fn dollar_variable(text: &str, cmd_env: &HashMap<String, String>) -> Option<(String, usize)> {
    let body = &text[1..];
    let (name, length) = match body.strip_prefix('{') {
        Some(braced) => {
            let end = braced.find('}')?;
            (braced[..end].to_owned(), end + 3)
        }
        None => {
            let (name, offset) = match body.get(..4) {
                Some(prefix) if prefix.eq_ignore_ascii_case("env:") => (&body[4..], 5),
                _ => (body, 1),
            };
            let name = identifier(name);
            (name.to_owned(), name.len() + offset)
        }
    };
    if name.is_empty() {
        return None;
    }
    Some((variable(&name, cmd_env)?, length))
}

/// The variable a `%` spells at the start of `text` — `%NAME%`, the way `cmd` writes it — and
/// how many bytes of `text` it takes.
fn percent_variable(text: &str, cmd_env: &HashMap<String, String>) -> Option<(String, usize)> {
    let end = text[1..].find('%')?;
    let name = &text[1..1 + end];
    let is_name = !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    if !is_name {
        return None;
    }
    Some((variable(name, cmd_env)?, end + 2))
}

fn path_is_within(path: &Path, root: &Path) -> bool {
    let path = canonical_or_lexical(path);
    let root = canonical_or_lexical(root);
    if cfg!(windows) {
        let path = path.to_string_lossy().to_ascii_lowercase();
        let root = root.to_string_lossy().to_ascii_lowercase();
        path == root || path.starts_with(&format!("{root}\\"))
    } else {
        path == root || path.starts_with(root)
    }
}

fn canonical_or_lexical(path: &Path) -> PathBuf {
    if let Ok(path) = dunce::canonicalize(path) {
        return normalize_lexically(&path);
    }
    if let Some(parent) = path.parent()
        && let Ok(parent) = dunce::canonicalize(parent)
        && let Some(name) = path.file_name()
    {
        return normalize_lexically(&parent.join(name));
    }
    normalize_lexically(path)
}

fn normalize_lexically(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                normalized.push(component.as_os_str());
            }
        }
    }
    normalized
}

fn has_alternate_data_stream(path: &str) -> bool {
    let bytes = path.as_bytes();
    for (index, byte) in bytes.iter().enumerate() {
        if *byte != b':' {
            continue;
        }
        if index == 1 && bytes.first().is_some_and(u8::is_ascii_alphabetic) {
            continue;
        }
        if path[index..].contains("://") {
            continue;
        }
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SandboxPermissions, SandboxPolicy};

    #[test]
    fn read_only_rejects_redirection() {
        let env =
            SandboxEnvironment::new(Some(PathBuf::from("workspace")), SandboxPolicy::ReadOnly);
        let cmd = SandboxedCommand {
            argv: vec!["cmd".into(), "/c".into(), "echo x > file.txt".into()],
            env: Default::default(),
            cwd: Some(PathBuf::from("workspace")),
            timeout: None,
            output_sink: None,
        };

        assert!(validate_command(&env, &cmd).is_err());
    }

    #[test]
    fn creating_the_repository_metadata_is_refused_like_any_other_write_into_it() {
        // `git init` makes `.git` in the working directory, and so does a clone into it. The
        // protected-name check refuses them under ReadOnly and WorkspaceWrite alike, the same way
        // it refuses `mkdir .git`.
        let commands = [
            "git init",
            "cmd /c git init",
            "git -C . init",
            "git init -b main",
            "git.exe --initial-branch=main init",
            "powershell -NoProfile -Command \"git init\"",
            "cd sub && git init",
            "git clone git@example.com:repo.git .",
        ];
        for policy in [SandboxPolicy::ReadOnly, SandboxPolicy::WorkspaceWrite] {
            for text in commands {
                let error = validate_command(&env(policy), &command("workspace", text))
                    .expect_err("refused");
                if policy == SandboxPolicy::WorkspaceWrite {
                    assert!(
                        error.to_string().contains("protected"),
                        "{policy:?} {text:?}: {error}"
                    );
                }
            }
        }
    }

    #[test]
    fn git_commands_that_do_not_create_the_repository_metadata_still_pass() {
        for text in [
            "git status",
            "git commit -m init",
            "git log -n 1 init",
            "git init subdir",
            "git clone git@example.com:repo.git",
            "git clone --depth 1 -b main git@example.com:repo.git",
        ] {
            validate_command(&env(SandboxPolicy::WorkspaceWrite), &command("workspace", text))
                .unwrap_or_else(|error| panic!("{text:?} must pass: {error}"));
        }
    }

    /// The command as the shell tool hands it to the sandbox, launched by `bash`, `powershell`
    /// or `cmd`.
    fn launched(shell: &str, text: &str) -> SandboxedCommand {
        let argv: Vec<&str> = match shell {
            "bash" => vec!["bash", "--noprofile", "--norc", "-c", text],
            "powershell" => {
                vec!["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", text]
            }
            _ => vec!["cmd.exe", "/S", "/C", text],
        };
        SandboxedCommand {
            argv: argv.into_iter().map(str::to_owned).collect(),
            env: Default::default(),
            cwd: Some(PathBuf::from("workspace")),
            timeout: None,
            output_sink: None,
        }
    }

    fn without_os_filesystem_isolation(
        policy: SandboxPolicy,
        cmd: &SandboxedCommand,
    ) -> Result<(), SandboxError> {
        validate_command_without_filesystem_isolation(&env(policy), cmd)
    }

    #[test]
    fn without_os_filesystem_isolation_read_only_runs_only_the_listed_reads() {
        // Delete, move and copy match none of the write-like patterns, so under the read-only
        // policy they ran wherever the OS did not stop them.
        for text in [
            "rm -rf src",
            "cp a b",
            "mv a b",
            "copy a b",
            "touch x",
            "tee f",
            "sed -i s/a/b/ f",
            "Remove-Item -Recurse -Force src",
            "Copy-Item a b",
            "Move-Item a b",
            "Add-Content f x",
            "git checkout -- .",
            "git clean -fd",
            "git stash",
            "node -e process.exit()",
            "cargo --version",
            "bash -c \"curl x\"",
        ] {
            let error = without_os_filesystem_isolation(
                SandboxPolicy::ReadOnly,
                &command("workspace", text),
            )
            .expect_err(&format!("{text:?} was not refused"));
            assert!(error.to_string().contains("not known to be read-only"), "{text:?}: {error}");
        }
        for text in
            ["ls -la src/", "cat README.md", "git status", "git log --oneline -n 5", "echo hello"]
        {
            without_os_filesystem_isolation(SandboxPolicy::ReadOnly, &command("workspace", text))
                .unwrap_or_else(|error| panic!("{text:?} must run: {error}"));
        }

        // Where the OS confines the child, the guard leaves the same commands to it.
        for text in ["rm -rf src", "cp a b", "touch x", "Remove-Item -Recurse -Force src"] {
            validate_command(&env(SandboxPolicy::ReadOnly), &command("workspace", text))
                .unwrap_or_else(|error| panic!("{text:?}: {error}"));
        }
    }

    #[test]
    fn without_os_filesystem_isolation_workspace_write_keeps_file_commands_to_the_workspace() {
        for (shell, text, reason) in [
            ("bash", "cp a.txt ../outside/b.txt", "outside"),
            ("bash", "mv a.txt ../outside/b.txt", "outside"),
            ("bash", "cp -r src ../outside", "outside"),
            ("bash", "cp -t ../outside a b", "outside"),
            ("bash", "cp --target-directory=../outside a b", "outside"),
            ("bash", "rm -rf ..", "outside"),
            ("bash", "rm -- ../outside/a", "outside"),
            ("bash", "rmdir ../outside", "outside"),
            ("bash", "touch ../outside/x", "outside"),
            ("bash", "tee ../outside/log.txt", "outside"),
            ("bash", "truncate -s 0 ../outside/x", "outside"),
            ("bash", "dd if=a of=../outside/b", "outside"),
            ("bash", "sed -i s/a/b/ ../outside/f", "outside"),
            ("bash", "sed -inE s/a/b/ ../outside/f", "outside"),
            ("bash", "ls | tee ../outside/log.txt", "outside"),
            ("bash", "echo a && cp a ../outside/b", "outside"),
            ("bash", "find . -name x | xargs rm -rf ../outside", "outside"),
            ("bash", "sudo rm -rf ../outside", "outside"),
            ("bash", "bash -c \"rm -rf ../outside\"", "outside"),
            ("bash", "rm -rf .agents", "protected"),
            ("bash", "sed -i s/a/b/ .git/config", "protected"),
            ("powershell", "Copy-Item a.txt ..\\outside\\b.txt", "outside"),
            ("powershell", "Copy-Item -Path a.txt -Destination ..\\outside", "outside"),
            ("powershell", "Move-Item -Force a.txt ..\\outside", "outside"),
            ("powershell", "Remove-Item -Recurse -Force ..\\outside", "outside"),
            (
                "powershell",
                "Remove-Item -LiteralPath ..\\outside\\a.txt, ..\\outside\\b.txt",
                "outside",
            ),
            ("powershell", "rm ..\\outside\\a.txt, ..\\outside\\b.txt", "outside"),
            ("powershell", "Add-Content ..\\outside\\f x", "outside"),
            ("powershell", "Set-Content ..\\outside\\f x", "outside"),
            ("powershell", "Set-Content -Path ..\\outside\\f -Value x", "outside"),
            ("powershell", "Clear-Content ..\\outside\\f", "outside"),
            ("powershell", "\"x\" | Out-File ..\\outside\\f", "outside"),
            ("powershell", "New-Item -ItemType Directory ..\\outside\\d", "outside"),
            ("powershell", "Rename-Item -Path a.txt -NewName ..\\outside\\b.txt", "outside"),
            ("powershell", "cmd /c copy a.txt ..\\outside\\b.txt", "outside"),
            ("powershell", "Set-Content .git\\hooks\\pre-commit x", "protected"),
            ("cmd", "copy a.txt ..\\outside\\b.txt", "outside"),
            ("cmd", "move /Y a.txt ..\\outside", "outside"),
            ("cmd", "del /f ..\\outside\\a.txt", "outside"),
            ("cmd", "rmdir /s /q ..\\outside", "outside"),
            ("cmd", "ren .git gitx", "protected"),
            ("cmd", "mkdir .slab", "protected"),
            (
                "cmd",
                "powershell -NoProfile -Command \"Remove-Item -Recurse -Force ..\\outside\"",
                "outside",
            ),
        ] {
            let error = without_os_filesystem_isolation(
                SandboxPolicy::WorkspaceWrite,
                &launched(shell, text),
            )
            .expect_err(&format!("{shell} {text:?} was not refused"));
            assert!(error.to_string().contains(reason), "{shell} {text:?}: {error}");
        }

        // Where the OS confines the child, the guard does not read these commands.
        validate_command(
            &env(SandboxPolicy::WorkspaceWrite),
            &launched("bash", "cp a.txt ../outside/b.txt"),
        )
        .unwrap_or_else(|error| panic!("{error}"));
    }

    #[test]
    fn without_os_filesystem_isolation_workspace_write_still_runs_file_commands_inside() {
        for (shell, text) in [
            ("bash", "cp -r src dst"),
            ("bash", "mv a b"),
            ("bash", "cp a"),
            ("bash", "rm -rf node_modules ./target"),
            ("bash", "touch a b"),
            ("bash", "touch -d 2020-01-01 a"),
            ("bash", "tee log.txt"),
            ("bash", "truncate -s 0 a"),
            ("bash", "dd if=a of=b"),
            ("bash", "sed -i s/a/b/ src/main.rs"),
            ("bash", "sed -n 1,5p f"),
            ("bash", "sed -e s/a/b/ src/main.rs"),
            ("bash", "cp /etc/hosts ."),
            ("bash", "cargo build"),
            ("bash", "ls | tee log.txt"),
            ("bash", "find . -name x | xargs rm"),
            ("powershell", "Copy-Item -Recurse src dst"),
            ("powershell", "Copy-Item src"),
            ("powershell", "Move-Item a -Destination b"),
            ("powershell", "Remove-Item -Recurse -Force build"),
            ("powershell", "Set-Content -Path out.txt -Value see C:\\elsewhere"),
            ("powershell", "Set-Content out.txt see C:\\elsewhere"),
            ("powershell", "Out-File -Encoding utf8 out.txt"),
            ("powershell", "Get-Content a | Set-Content b"),
            ("powershell", "New-Item -ItemType Directory -Path build"),
            ("powershell", "mkdir build"),
            ("powershell", "Rename-Item a.txt b.txt"),
            ("cmd", "copy /Y a b"),
            ("cmd", "copy \"C:\\elsewhere\\a.txt\" ."),
            ("cmd", "move a b"),
            ("cmd", "del /f /q a.txt"),
            ("cmd", "rmdir /s /q build"),
            ("cmd", "ren a.txt b.txt"),
            ("cmd", "mkdir a b"),
        ] {
            without_os_filesystem_isolation(SandboxPolicy::WorkspaceWrite, &launched(shell, text))
                .unwrap_or_else(|error| panic!("{shell} {text:?} must run: {error}"));
        }
    }

    #[test]
    fn targets_are_checked_where_the_shell_points_them() {
        let mut cmd = launched("bash", "");
        cmd.env.insert("OUT".to_owned(), "C:\\elsewhere\\out".to_owned());
        cmd.env.insert("HOME".to_owned(), "C:\\elsewhere\\home".to_owned());
        let mut checks = |shell: &str, text: &str| {
            cmd.argv = launched(shell, text).argv;
            without_os_filesystem_isolation(SandboxPolicy::WorkspaceWrite, &cmd)
        };

        for (shell, text) in [
            ("bash", "rm -rf ~/outside"),
            ("bash", "cp a $OUT/x"),
            ("bash", "mv a ${OUT}/y"),
            ("cmd", "del /f %OUT%\\a.txt"),
            ("powershell", "Remove-Item $env:OUT\\x"),
            ("powershell", "Out-File -FilePath $OUT\\y"),
        ] {
            let error = checks(shell, text).expect_err("refused");
            assert!(error.to_string().contains("outside"), "{shell} {text:?}: {error}");
        }
        // A variable that is not set anywhere stays as written: a name inside the workspace.
        checks("bash", "rm -rf $SLAB_NOT_SET_ANYWHERE/x").unwrap_or_else(|error| panic!("{error}"));
    }

    #[test]
    fn read_only_judges_a_program_with_fixed_arguments_on_what_it_is_told_to_do() {
        let root = std::env::current_dir().unwrap().join("workspace");
        let root = root.to_string_lossy().into_owned();
        let env = SandboxEnvironment::new(Some(PathBuf::from(&root)), SandboxPolicy::ReadOnly);
        let program = |argv: &[&str]| SandboxedCommand {
            argv: argv.iter().map(|argument| argument.to_string()).collect(),
            env: Default::default(),
            cwd: Some(PathBuf::from(&root)),
            timeout: None,
            output_sink: None,
        };

        // The agent's own git tools run `git -C <workspace> status`: the option only restates
        // the working directory.
        for argv in [
            vec!["git", "-C", root.as_str(), "status", "--porcelain=v1", "-b"],
            vec!["git", "-C", root.as_str(), "diff", "--cached"],
            vec!["git", "status", "--porcelain"],
        ] {
            validate_command_without_filesystem_isolation(&env, &program(&argv))
                .unwrap_or_else(|error| panic!("{argv:?} must run: {error}"));
        }
        for argv in [
            vec!["git", "-C", "C:\\elsewhere", "status"],
            vec!["git", "-C", "..", "status"],
            vec!["git", "commit", "-m", "x"],
            vec!["cargo", "check", "--quiet", "--workspace"],
            vec!["sh", "-c", "rm -rf src"],
        ] {
            let error = validate_command_without_filesystem_isolation(&env, &program(&argv))
                .expect_err("refused");
            assert!(error.to_string().contains("refused"), "{argv:?}: {error}");
        }
    }

    #[test]
    fn a_url_in_a_command_is_not_a_network_denial() {
        // Whether a command reaches the network is the operating system's to enforce — bwrap's
        // `--unshare-net`, the seccomp filter, seatbelt. The guard cannot tell a command that
        // connects from one that quotes an address, and refusing both refused `git commit -m
        // "fix https://…"` while letting `curl example.com` through.
        for text in [
            "git commit -m fix https://github.com/o/r/issues/1",
            "git remote add origin https://github.com/o/r.git",
            "echo https://example.com > notes.txt",
        ] {
            validate_command(&env(SandboxPolicy::WorkspaceWrite), &command("workspace", text))
                .unwrap_or_else(|error| panic!("{text:?}: {error}"));
        }
        without_os_filesystem_isolation(
            SandboxPolicy::ReadOnly,
            &command("workspace", "grep -rn https://example.com src"),
        )
        .unwrap_or_else(|error| panic!("{error}"));
    }

    fn command(cwd: &str, text: &str) -> SandboxedCommand {
        SandboxedCommand {
            argv: vec!["cmd".into(), "/c".into(), text.into()],
            env: Default::default(),
            cwd: Some(PathBuf::from(cwd)),
            timeout: None,
            output_sink: None,
        }
    }

    fn env(policy: SandboxPolicy) -> SandboxEnvironment {
        SandboxEnvironment::new(Some(PathBuf::from("workspace")), policy)
    }

    #[test]
    fn workspace_write_rejects_protected_path() {
        let env = SandboxEnvironment::new(
            Some(PathBuf::from("workspace")),
            SandboxPolicy::WorkspaceWrite,
        );
        let command = if cfg!(windows) { "echo x > .GiT\\config" } else { "echo x > .GiT/config" };
        let cmd = SandboxedCommand {
            argv: vec!["cmd".into(), "/c".into(), command.into()],
            env: Default::default(),
            cwd: Some(PathBuf::from("workspace")),
            timeout: None,
            output_sink: None,
        };

        assert!(validate_command(&env, &cmd).is_err());
    }

    #[test]
    fn workspace_write_allows_configured_root() {
        let mut permissions = SandboxPermissions::default();
        permissions.writable_roots.push(PathBuf::from("extra"));
        let env = SandboxEnvironment::with_permissions(
            Some(PathBuf::from(".")),
            SandboxPolicy::WorkspaceWrite,
            permissions,
        );
        let cmd = SandboxedCommand {
            argv: vec!["cmd".into(), "/c".into(), "echo x > extra\\ok.txt".into()],
            env: Default::default(),
            cwd: Some(PathBuf::from(".")),
            timeout: None,
            output_sink: None,
        };

        assert!(validate_command(&env, &cmd).is_ok());
    }

    /// Regression: `/dev/null` is a discard sink, not a write target — the
    /// guard used to join it with the cwd (`C:\…\dev\null`) and refuse the
    /// most common shell idiom with an inactionable error.
    #[test]
    fn workspace_write_allows_discard_sink_redirections() {
        let env = SandboxEnvironment::new(
            Some(PathBuf::from("workspace")),
            SandboxPolicy::WorkspaceWrite,
        );
        for command in
            ["echo x 2>/dev/null", "noise > /dev/null 2>&1", "echo x > $null", "dir > NUL"]
        {
            let cmd = SandboxedCommand {
                argv: vec!["bash".into(), "-c".into(), command.into()],
                env: Default::default(),
                cwd: Some(PathBuf::from("workspace")),
                timeout: None,
                output_sink: None,
            };
            assert!(
                validate_command(&env, &cmd).is_ok(),
                "discard-sink redirection must pass: {command}"
            );
        }

        // A REAL file target is still checked normally.
        let cmd = SandboxedCommand {
            argv: vec!["bash".into(), "-c".into(), "echo x > /etc/passwd.copy".into()],
            env: Default::default(),
            cwd: Some(PathBuf::from("workspace")),
            timeout: None,
            output_sink: None,
        };
        assert!(validate_command(&env, &cmd).is_err());
    }
}
