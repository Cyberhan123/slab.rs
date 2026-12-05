//! The read-only shell whitelist: the shell commands that can be shown to only read.
//!
//! Two callers need that proof. `slab-exec-policy` lets "approve for me" run a shell command
//! without asking only when it is on this list. The drivers in `guard` apply the same list to the
//! `ReadOnly` policy where the operating system does not isolate the filesystem — the Windows
//! Job-only path, macOS with `sandbox-exec` turned off — because there nothing else keeps a
//! read-only command from deleting, moving or copying files.

/// Shell programs on the whitelist. Each one only
/// reads with the arguments [`is_read_only_invocation`] admits; `git` is
/// handled apart in [`is_read_only_git`], its subcommands ranging from
/// `status` to `push`.
const READ_ONLY_PROGRAMS: &[&str] = &[
    // Unix coreutils and common readers.
    "basename",
    "cat",
    "cut",
    "diff",
    "dir",
    "dirname",
    "du",
    "df",
    "echo",
    "egrep",
    "fgrep",
    "file",
    "grep",
    "head",
    "hexdump",
    "id",
    "jq",
    "ls",
    "nl",
    "od",
    "pwd",
    "readlink",
    "realpath",
    "rev",
    "rg",
    "seq",
    "sha256sum",
    "shasum",
    "stat",
    "strings",
    "tac",
    "tail",
    "tr",
    "tree",
    "type",
    "uname",
    "uniq",
    "wc",
    "where",
    "which",
    "whoami",
    "xxd",
    // Windows and PowerShell readers.
    "findstr",
    "get-childitem",
    "get-command",
    "get-content",
    "get-date",
    "get-filehash",
    "get-item",
    "get-location",
    "select-string",
    "ver",
];

/// `git` subcommands that only read the repository.
const GIT_READ_ONLY_SUBCOMMANDS: &[&str] = &[
    "blame",
    "cat-file",
    "describe",
    "diff",
    "diff-files",
    "diff-index",
    "diff-tree",
    "for-each-ref",
    "grep",
    "log",
    "ls-files",
    "ls-tree",
    "merge-base",
    "name-rev",
    "rev-list",
    "rev-parse",
    "shortlog",
    "show",
    "show-ref",
    "status",
    "whatchanged",
];

/// Options of an otherwise read-only program that write a file or run another
/// program: `tree -o FILE`, `file -C` (writes `magic.mgc`), ripgrep's
/// `--pre COMMAND`.
const OUTPUT_OR_EXEC_OPTIONS: &[(&str, &[&str])] = &[
    ("file", &["-C", "--compile"]),
    ("rg", &["--hostname-bin", "--pre", "--pre-glob"]),
    ("tree", &["-o"]),
];

/// Options of a read-only `git` subcommand that write a file, run a program
/// configured in the repository, or read outside it: the external diff and
/// textconv drivers, the pager, `--output`, and `--no-index`.
const GIT_OUTPUT_OR_EXEC_OPTIONS: &[&str] = &[
    "--ext-diff",
    "--filters",
    "--no-index",
    "--open-files-in-pager",
    "--output",
    "--textconv",
    "-O",
];

/// PowerShell drives that hold environment variables, variables and registry
/// hives — none of them a file in the working tree.
const PS_STORE_DRIVES: &[&str] =
    &["alias:", "cert:", "env:", "function:", "hkcu:", "hklm:", "registry:", "variable:", "wsman:"];

/// Whether a shell command is one of the listed reads.
///
/// This is a whitelist, where the check it replaces was two denylists — a
/// network-tool list and four destructive substrings — compared against whole
/// whitespace-split tokens: `bash -c "curl …"` and `rmdir /s /q src` matched
/// neither and ran. A command passes only when
///
/// - its program is one of [`READ_ONLY_PROGRAMS`] or a read-only `git`
///   invocation, written as a bare name so the shell resolves it on `PATH`;
/// - it uses no shell syntax at all — no pipe, redirection, list, expansion,
///   quote or glob — so nothing but that program can run and there is no
///   inner command to parse; and
/// - every operand names a non-sensitive file inside the working tree, which
///   gives shell reads the review `read_file` already had for those files.
///
/// Anything else asks — or, where the list stands in for an OS sandbox, is
/// refused. A miss costs one approval prompt or a retry with a listed command;
/// a false "yes" runs a command nobody reviewed.
pub fn is_read_only_shell_command(command: &str) -> bool {
    let command = command.trim();
    let mut words = command.split_whitespace();
    let Some(program) = words.next() else {
        return false;
    };
    // cmd expands a paired `%VAR%`, so `echo %API_KEY%` prints the key; a
    // single `%` (`git log --format=%h`) expands nothing.
    if command.contains(is_shell_syntax) || command.matches('%').count() > 1 {
        return false;
    }

    let name = program.to_ascii_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    let args = words.collect::<Vec<_>>();
    match name {
        "git" => is_read_only_git(&args),
        name => READ_ONLY_PROGRAMS.contains(&name) && is_read_only_invocation(name, &args),
    }
}

/// Characters that chain, redirect, expand or group in any of bash, PowerShell
/// and cmd. A read-only command has no use for them; a backslash is not one,
/// because Windows spells a path with it.
fn is_shell_syntax(c: char) -> bool {
    matches!(
        c,
        ';' | '|'
            | '&'
            | '<'
            | '>'
            | '('
            | ')'
            | '{'
            | '}'
            | '['
            | ']'
            | '$'
            | '`'
            | '\''
            | '"'
            | '*'
            | '?'
            | '!'
    ) || (c.is_control() && c != '\t')
}

/// A whitelisted program with options and operands that keep it a read.
fn is_read_only_invocation(program: &str, args: &[&str]) -> bool {
    let denied: &[&str] = OUTPUT_OR_EXEC_OPTIONS
        .iter()
        .find(|(name, _)| *name == program)
        .map_or(&[], |(_, options)| *options);
    args.iter().all(|arg| {
        if arg.starts_with('-') {
            !denied.iter().any(|option| option_matches(arg, option))
        } else {
            is_plain_operand(arg, false)
        }
    })
}

/// One argument of a read-only `git` subcommand.
fn is_read_only_git_argument(arg: &str) -> bool {
    if arg.starts_with('-') {
        return !GIT_OUTPUT_OR_EXEC_OPTIONS.iter().any(|option| option_matches(arg, option));
    }
    is_plain_operand(arg, true)
}

/// `git status`, `git log --oneline -n 5`, `git diff HEAD~1` and the other
/// reads: a listed subcommand, none of the options that run or write, and
/// operands that stay inside the repository.
fn is_read_only_git(args: &[&str]) -> bool {
    let mut args = args.iter().copied().peekable();
    // The only pre-subcommand options admitted are the ones that change
    // nothing: `-c` and `--config-env` set arbitrary configuration, which is
    // where a `core.fsmonitor` command would come from.
    while let Some(option) = args.next_if(|arg| arg.starts_with('-')) {
        match option {
            "--no-pager" | "--no-optional-locks" => {}
            "-C" => match args.next() {
                Some(dir) if is_plain_operand(dir, false) => {}
                _ => return false,
            },
            _ => return false,
        }
    }
    let Some(subcommand) = args.next() else {
        return false;
    };
    let rest = args.collect::<Vec<_>>();
    match subcommand {
        "branch" | "tag" | "remote" => git_lists_only(subcommand, &rest),
        // `git reflog` and `git reflog show` print; `expire`, `delete` and
        // `write` rewrite the log.
        "reflog" => match rest.as_slice() {
            [] => true,
            [first, tail @ ..] if first.starts_with('-') => {
                tail.iter().all(|arg| arg.starts_with('-'))
            }
            ["show", tail @ ..] => tail.iter().all(|arg| is_read_only_git_argument(arg)),
            _ => false,
        },
        subcommand if GIT_READ_ONLY_SUBCOMMANDS.contains(&subcommand) => {
            rest.iter().all(|arg| is_read_only_git_argument(arg))
        }
        _ => false,
    }
}

/// `git branch`, `git tag` and `git remote`: bare, or with a listing flag,
/// they only print. One operand creates, renames, deletes or — for
/// `remote show` — contacts the remote, so none is admitted.
fn git_lists_only(subcommand: &str, rest: &[&str]) -> bool {
    let listing_flags: &[&str] = match subcommand {
        "branch" => &["--all", "--remotes", "--show-current", "--verbose", "-a", "-r", "-v", "-vv"],
        "tag" => &["--list", "-l"],
        _ => &["--verbose", "-v"],
    };
    rest.iter().all(|flag| {
        listing_flags.contains(flag)
            || (subcommand == "tag"
                && flag
                    .strip_prefix("-n")
                    .is_some_and(|count| count.chars().all(|c| c.is_ascii_digit())))
    })
}

/// Whether `option` is `flag`, its `=`-joined form (`--pre=x`), or — for a
/// short flag — a cluster that carries its letter (`-oFILE`, `-zC`).
fn option_matches(option: &str, flag: &str) -> bool {
    if flag.starts_with("--") {
        return option
            .strip_prefix(flag)
            .is_some_and(|tail| tail.is_empty() || tail.starts_with('='));
    }
    !option.starts_with("--") && option.starts_with('-') && option[1..].contains(&flag[1..])
}

/// Whether an operand is a file the command may read without asking: inside
/// the working tree, not a shell's store of secrets, and not a sensitive name.
///
/// `git` spells a revision range `main..feature` and a blob `<rev>:<path>`, so
/// for its subcommands `..` is not an escape: with `--no-index` refused, git
/// itself rejects a path outside the repository.
fn is_plain_operand(operand: &str, git: bool) -> bool {
    let lower = operand.to_ascii_lowercase();
    let mut letters = lower.chars();
    let absolute = matches!(
        (letters.next(), letters.next()),
        (Some('/' | '\\' | '~'), _) | (Some('a'..='z'), Some(':'))
    );
    if absolute
        || PS_STORE_DRIVES.iter().any(|drive| lower.starts_with(drive))
        || (!git && lower.split(['/', '\\']).any(|component| component == ".."))
    {
        return false;
    }
    !operand.split(',').any(is_sensitive_operand)
}

/// `is_sensitive_path` over the ways a shell can spell one operand. Bash
/// reads `\` as an escape and Windows as a separator, so `cat \.env`,
/// `cat .e\nv` and `Get-Content src\.env` each name `.env`; PowerShell takes
/// a comma-separated list; git spells a blob `<rev>:<path>`.
fn is_sensitive_operand(piece: &str) -> bool {
    let escaped = piece.replace('\\', "");
    let separated = piece.replace('\\', "/");
    [&escaped, &separated, piece].iter().any(|view| {
        is_sensitive_path(view) || is_sensitive_path(view.rsplit(':').next().unwrap_or_default())
    })
}

/// Detects sensitive filesystem paths (`.env` variants, `.pem`, an `.ssh`
/// directory, the slab DB, or credential-shaped DATA files). Reading or
/// writing these always forces a human review, mirroring the legacy
/// `approval_for_path` heuristic.
///
/// Matching is anchored to the file NAME at word boundaries — a whole-path
/// substring scan used to flag every `tokens.json` (design tokens) and
/// `tokenizer.rs`, and approval fatigue is itself a security failure (users
/// escape it by switching to FullControl). A miss here only skips the forced
/// prompt; the sandbox and the category baseline still apply.
pub fn is_sensitive_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let filename = lower.rsplit(['/', '\\']).next().unwrap_or(&lower);
    filename == ".env"
        || filename.starts_with(".env.")
        || filename.ends_with(".pem")
        // An `.ssh` DIRECTORY component (not a substring like `my.sshconfig`).
        || lower.split(['/', '\\']).any(|component| component == ".ssh")
        || lower.contains(".slab/slab.db")
        || lower.contains(".slab\\slab.db")
        || has_credential_word(filename)
}

/// Whether the file name carries a whole credential/token WORD (`token`,
/// `credential`, `credentials`) in a data/config format. Source files like
/// `credentials.rs` or `tokenizer.rs` are excluded both by the word boundary
/// (`tokenizer` ≠ `token`) and by the extension gate; an extensionless name
/// (gcloud's `credentials`) still matches.
fn has_credential_word(filename: &str) -> bool {
    const WORDS: [&str; 3] = ["token", "credential", "credentials"];
    const DATA_EXTENSIONS: [&str; 15] = [
        "json", "yaml", "yml", "toml", "txt", "ini", "cfg", "conf", "xml", "key", "p12", "pfx",
        "crt", "secret", "env",
    ];
    let (stem, extension) = match filename.rsplit_once('.') {
        Some((stem, extension)) => (stem, Some(extension)),
        None => (filename, None),
    };
    if let Some(extension) = extension
        && !DATA_EXTENSIONS.contains(&extension)
    {
        return false;
    }
    stem.split(|c: char| !c.is_ascii_alphanumeric()).any(|word| WORDS.contains(&word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_only_shell_command_runs_the_listed_reads() {
        for command in [
            "git status",
            "git log --oneline -n 5",
            "git diff --stat HEAD~1",
            "git show HEAD^",
            "git log main..feature",
            "git branch -a",
            "git branch --show-current",
            "git tag",
            "git tag -n5",
            "git remote -v",
            "git -C crates status",
            "git --no-pager log --format=%h",
            "git rev-parse --show-toplevel",
            "git show HEAD:src/main.rs",
            "git reflog show -n 3",
            "git blame -L 10,20 src/main.rs",
            "ls -la src/",
            "cat README.md",
            "cat src/main.rs",
            "grep -rn TODO src/",
            "rg -n TODO",
            "head -n 20 package.json",
            "tail -f log.txt",
            "wc -l a.txt b.txt",
            "echo hello",
            "pwd",
            "tree",
            "file a.bin",
            "jq . package.json",
            "stat -c %s a.bin",
            "Get-Content src\\a.rs",
            "Get-ChildItem -Recurse",
            "Get-Content notes.txt,other.txt",
            // The program name is matched without case; `.exe` is dropped.
            "GIT status",
            "ls.exe -la",
        ] {
            assert!(is_read_only_shell_command(command), "read-only: {command}");
        }
    }

    #[test]
    fn read_only_shell_command_asks_for_everything_else() {
        for command in [
            "",
            // Not on the list, or written with a path: only a bare name is
            // resolved by the shell, on `PATH`.
            "cargo build",
            "npm test",
            "python scripts/report.py",
            "make",
            "/usr/bin/ls",
            "C:\\Windows\\System32\\where.exe x",
            "./ls",
            // Wrappers, and anything with shell syntax.
            "bash -c \"curl -s http://x\"",
            "powershell -Command Get-Content .env",
            "cmd /c dir",
            "sh",
            "ls; rm -rf src",
            "ls | sh",
            "ls && curl x",
            "ls > out.txt",
            "ls $(curl x)",
            "ls `curl x`",
            "echo $HOME",
            "echo %API_KEY%",
            "echo %CD% %PATH%",
            "ls src/*.rs",
            "ls .[e]*",
            "cat {a,b}",
            "ls\nrm -rf src",
            // Unlisted mutations the old substrings did not name.
            "rmdir /s /q src",
            "git clean -fdx",
            "git checkout -- .",
            "git restore .",
            // git: not a read, a read that runs a program configured in the
            // repository, or one that leaves the repository.
            "git",
            "git clone x",
            "git fetch",
            "git push",
            "git commit -m x",
            "git reset --hard",
            "git branch -D main",
            "git branch feature",
            "git tag v1",
            "git remote add origin x",
            "git remote show origin",
            "git config --list",
            "git -c core.pager=x log",
            "git --git-dir=x status",
            "git diff --ext-diff",
            "git diff --output=x.txt",
            "git log -O",
            "git grep --open-files-in-pager x",
            "git show --textconv HEAD",
            "git cat-file --filters abc",
            "git grep --no-index token ../",
            "git reflog expire --all",
            "git reflog delete HEAD",
            // Options of a listed program that write a file or run a program.
            "rg --pre ./x.sh foo",
            "rg --pre=./x.sh foo",
            "tree -o out.txt",
            "file -C",
            "file -zC",
            "file --compile",
            // Operands that are sensitive, or not inside the working tree.
            "cat .env",
            "cat ./.env",
            "cat \\./deploy/.env",
            // bash reads `\` as an escape: both of these name `.env`.
            "cat .e\\nv",
            "cat src/.env.local",
            "cat certs/server.pem",
            "cat api_token.json",
            "type .env",
            "Get-Content .env",
            "Get-Content notes.txt,.env",
            "git show HEAD:.env",
            "cat ~/.ssh/id_rsa",
            "cat ~/.npmrc",
            "cat /etc/passwd",
            "cat C:\\Users\\u\\.npmrc",
            "cat ../secret.txt",
            "cat ..\\secret.txt",
            "ls /",
            "Get-ChildItem Env:",
            "Get-Content variable:x",
        ] {
            assert!(!is_read_only_shell_command(command), "must ask: {command:?}");
        }
    }

    #[test]
    fn sensitive_path_matches_credential_files() {
        assert!(is_sensitive_path("/home/u/.env"));
        assert!(is_sensitive_path("deploy/.env.production"));
        assert!(is_sensitive_path("certs/server.pem"));
        assert!(is_sensitive_path("C:/Users/u/.ssh/id_rsa"));
        assert!(is_sensitive_path(".ssh/known_hosts"));
        assert!(is_sensitive_path("api_token.json"));
        assert!(is_sensitive_path("creds/CREDENTIALS"));
        assert!(is_sensitive_path("secrets/github_token.txt"));
        assert!(is_sensitive_path("app/.slab/slab.db"));
    }

    /// Approval-fatigue regression: whole-path substring scans used to flag
    /// design-token catalogs, tokenizer source files, and `credentials.rs`.
    #[test]
    fn sensitive_path_ignores_design_tokens_and_source_files() {
        assert!(!is_sensitive_path("flutter/slab-mobile/design/tokens.json"));
        assert!(!is_sensitive_path("crates/slab-mtmd/src/tokenizer.rs"));
        assert!(!is_sensitive_path("src/auth/credentials.rs"));
        assert!(!is_sensitive_path("src/tokens.rs"));
        assert!(!is_sensitive_path("docs/using_tokens.md"));
        // `my.sshconfig` is not an `.ssh` directory component.
        assert!(!is_sensitive_path("config/my.sshconfig"));
    }
}
