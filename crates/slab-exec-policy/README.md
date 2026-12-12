# slab-exec-policy

The unified permission decision engine for slab agent tools. This crate is the
single owner of every `Allow` / `RequireApproval` / `Deny` verdict.

## Role

`slab-exec-policy` demotes the shell policy, the kernel risk analyzer, and the
sandbox to inputs feeding one decision engine. It owns:

- The verdict vocabulary: [`ExecDecision`] (`Allow` / `RequireApproval` /
  `Deny`), the per-session [`PermissionMode`], the popup persistence scope
  [`ApprovalScope`], and the global `agent.permissions` baseline
  [`PermissionBaseline`].
- The decision engine itself: the [`ExecPolicyPort`] trait the agent kernel
  calls, its concrete [`ExecPolicyEngine`] implementation, and a permissive
  [`AllowAllExecPolicy`] stub for tests.
- A per-category rule system (migrated and generalized from
  `slab-shell-command`) and the rule persistence port with a filesystem default.
- Hard-deny safety checks for destructive shell commands and sensitive paths —
  these refuse unconditionally, even under `FullControl`.
- The read-only shell whitelist, re-exported from `slab-sandboxing` (which also
  applies it under the `ReadOnly` sandbox policy where the OS does not isolate
  the filesystem), so that one list answers both "may this run unasked" and
  "does this only read".
- Progressive tool exposure: a bit-set of which tool categories the agent is
  allowed to *see* this turn, so read-only mode hides mutation tools from the
  tool list rather than merely blocking them after the fact.

Dependency position: `slab-agent → slab-exec-policy → slab-sandboxing`. The
baseline maps 1:1 onto [`slab_sandboxing::SandboxPolicy`].

## Decision model

The engine resolves each thread's effective behavior from its `PermissionMode`
(+ the global baseline for `Custom` and `ApproveForMe`), then evaluates an
operation in this order:

1. **Hard-deny safety** — destructive shell patterns and sensitive paths are
   refused regardless of mode.
2. **Policy/enterprise rules** — the immutable `policy.rules` partition is
   consulted first; a matching rule is authoritative. A policy `Block` denies
   unconditionally (even under `FullControl`) and cannot be overridden.
3. **`FullControl`** — allow everything that survived hard-deny + policy.
4. **`StrictReadOnly`** (`Custom` + `ReadOnly` baseline) — mutations denied;
   reads allowed.
5. **`RequestApproval` / `AcceptEdits`** — per-category base, then rules
   override. `RequestApproval` defaults every mutation to prompt. `AcceptEdits`
   (`ApproveForMe`) elevates the base to *allow* for operations the active
   baseline already permits: reads under `ReadOnly`; reads + in-workspace file
   edits + the whitelisted read-only shell commands under `WorkspaceWrite`;
   everything under `FullAccess`. The rest still prompt.
6. **Rules** — first match wins: `Allow` short-circuits to allow, `Block` denies,
   `RequireApproval` prompts. This runs for both `RequestApproval` and
   `AcceptEdits`, so a `Block` rule still denies an in-envelope op and an `Allow`
   rule can permit an out-of-envelope one.

`RequestApproval` and `AcceptEdits` gate invocation via the approval popup (or the
acceptEdits auto-allow), not tool *visibility*, so every category stays exposed.

The shell auto-allow under `AcceptEdits` is a whitelist
([`is_read_only_shell_command`]), not "absent from a denylist": the command
must be a listed read-only program or a read-only `git` invocation written as a
bare name, use no shell syntax, and name only non-sensitive operands inside the
working tree — which gives `cat .env` the review `read_file(".env")` already
had. Anything else prompts. An `Allow` rule the user remembered still holds for
the command it names, so an unlisted command stops asking once approved;
hard-deny safety and `Block` rules still apply.

## Exec rules

Tool operations can be refined with `.rule` / `.rules` files. The desktop/server
wiring loads these lazily — only `default.rules` (global) and the current
workspace's `hash-<workspace>.rules` (per-workspace), never the whole rules
directory — at startup and again whenever the open workspace changes. A
DB-backed store in `slab-app-core` records the
`hash-<workspace>.rules → absolute workspace path` mapping.

Rule files are evaluated in file-name then line-number order. Blank lines and
lines starting with `#` are ignored. The first matching rule wins:

```txt
network allow prefix https://api.foo.com
file_edit require_approval exact /workspace/secret.key
shell block contains Remove-Item
```

Each rule is `<category> <action> <matcher> <pattern>`. Categories are `shell`,
`file_edit`, `network`, `read_only`; actions are `allow`, `require_approval`,
`block`; matchers are `exact`, `prefix`, `contains`. The parser also accepts the
legacy 3-token `<action> <matcher> <pattern>` shell-only form, which loads with
category = `shell`.

A `prefix` ends where a name does, and what ends a name depends on the
category:

- `shell`: a word boundary, and no chained shell segment. `allow prefix cargo
  check` matches `cargo check -p slab-agent` but not `cargo checkout` or
  `cargo check && ...`.
- `file_edit`, `read_only`: a path separator. `allow prefix /home/me/app`
  matches `/home/me/app/src` but not `/home/me/apple`. Either separator
  counts, so a rule reads the same on every platform.
- `network`: a path, query or fragment when the pattern is shaped like a URL
  (`https://api.foo.com` matches `https://api.foo.com/v1`, not
  `https://api.foo.com.evil.tld/` or another port); a word boundary
  otherwise, because a `network` subject is usually a search query.

File paths use `exact` so a persisted allow targets the specific path;
commands and queries use `prefix`. A `read_only` subject is not always a
path — a tool's name, `task_status: <id>`, `<path>:<pattern>` — so a rule
for one of those has to name it whole; a tool is better scoped with
`tool=<pattern>`.

### Rule sources and precedence

Rules load from three scopes, evaluated in this priority order (first match
wins, and the engine consults each in the same order as the decision model
above):

1. **Policy** — `<rules_dir>/policy.rules`, a reserved, read-only file deployed
   by an administrator. Held in a separate immutable partition and consulted
   *first*, so a policy `Block` cannot be overridden by user, workspace, or
   global rules. Never written by the store; absent ⇒ no policy rules.
2. **Workspace** — `<rules_dir>/hash-<workspace>.rules` (`AlwaysInWorkspace`
   approvals).
3. **Global** — `<rules_dir>/default.rules` (`Always` approvals).

The host swaps both user partitions together whenever the open workspace
changes ([`ExecPolicyPort::replace_rules`]). The rules of the workspace
switched away from stop applying at once, and closing the workspace leaves only
the global rules, so a rule approved as "always in this workspace" never
follows the user into another workspace. A rule remembered with
`AlwaysInWorkspace` joins the workspace partition only while its own workspace
is the open one (or none is); it is persisted to that workspace's file and
applies the next time that workspace is opened.

An optional leading `tool=<pattern>` token scopes a rule to a tool name (a
trailing `*` globs namespaced tools, e.g. `tool=mcp__github__*`), and the `glob`
matcher supports `*`-patterns. Both are backward compatible: lines without them
keep their existing meaning.

## Boundaries

This crate owns the decision, not the execution. It does not:

- Execute commands or touch the filesystem beyond reading/writing rule files.
  Sandbox execution isolation lives in `slab-sandboxing`.
- Host approval transport — callers route the `RequireApproval` verdict through
  `slab-agent` / host ports.
- Persist rules to a database — the [`RuleStore`] port has an [`FsRuleStore`]
  default; the DB-backed implementation lives in `slab-app-core`.

A backward-compatibility [`ShellPolicy`] shim is kept so `slab-shell-command` and
`slab-agent-tools` compile during the migration; new code should use
`PermissionMode` + `PermissionBaseline`.

## Type

Rust library crate.

## Testing

```sh
cargo test -p slab-exec-policy
```

## License

AGPL-3.0-only. See [LICENSE](../../LICENSE).
