import {
  execFileSync,
  spawn,
  type ChildProcessWithoutNullStreams,
} from "node:child_process"
import { createServer } from "node:net"
import {
  chmodSync,
  createReadStream,
  createWriteStream,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
  type WriteStream,
} from "node:fs"
import { basename, delimiter, dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { setTimeout as delay } from "node:timers/promises"

import type { components } from "@slab/api/v1"

type Schema = components["schemas"]
export type AgentSessionRestored = Schema["AgentHistoryResponse"]
export type AgentThreadMessageResponse = Schema["AgentThreadMessageResponse"]
export type ChatToolCall = Schema["ChatToolCall"]
export type SessionResponse = Schema["SessionResponse"]
type TaskResponse = Schema["TaskResponse"]
type UiStateValueResponse = Schema["UiStateValueResponse"]
export type UnifiedModelResponse = Schema["UnifiedModelResponse"]

type JsonRequestInit = Omit<RequestInit, "body"> & {
  json?: unknown
}

export type ManagedProcess = {
  logs: string[]
  stop: () => Promise<void>
}

type ManagedChild = {
  child: ChildProcessWithoutNullStreams
  label: string
}

/** LLM backend the shared e2e stack drives. `local` (default) imports + loads
 * the pinned Qwen pack; `cloud` (`SLAB_E2E_LLM=cloud`) skips the local model
 * entirely — no pack import, no load — and points the assistant at a curated
 * cloud model sourced from the user's app_home `providers` registry (merged
 * into the generated settings by `readAppHomeProviders`). */
export type E2eLlmMode = "local" | "cloud"

export const e2eLlmMode: E2eLlmMode = process.env.SLAB_E2E_LLM === "cloud" ? "cloud" : "local"

/** Curated GLM flagship the cloud stack selects (see
 * `crates/slab-cloud-provider/src/activation.rs` — the strongest tool-calling
 * GLM; the catalog activates as soon as a big_model/zai provider is saved). */
export const CLOUD_MODEL_REMOTE_ID = "glm-5.3"

export type E2eRuntime = {
  databasePath: string
  databaseUrl: string
  e2eRootDir: string
  /** Per-run dir (under `persistentE2eRootDir/logs/<run-basename>`) that the
   * dev-process log sink writes to. Lives OUTSIDE `rootDir` so the teardown
   * `rmSync(rootDir)` (and mid-run crashes) never destroy the server trace. */
  logsDir: string
  llmMode: E2eLlmMode
  modelConfigDir: string
  pluginsDir: string
  repoRoot: string
  rootDir: string
  serverBaseUrl: string
  serverBind: string
  /** Stdout+stderr of the slab-server child, mirrored to `logsDir`/slab-server.log. */
  serverLogPath: string
  serverPort: number
  sessionStateDir: string
  settingsOverlayPath: string
  settingsPath: string
  uiBaseUrl: string
  uiPort: number
  workspaceRoot: string
}

export type LocalModelBootstrapOptions = {
  modelId: "Qwen2.5-0.5B-Instruct" | "Qwen3.5-9B"
  selectedPresetId?: string
  selectedVariantId: "Q4_K_M" | "Q8_0"
  load?: boolean
  selectForAssistant?: boolean
}

const setupSchemaUrl = "https://slab.reorgix.com/manifests/v1/settings-document.schema.json"
const supportDir = dirname(fileURLToPath(import.meta.url))
const packageRoot = resolve(supportDir, "../../..")
const repoRoot = resolve(packageRoot, "../..")
const persistentE2eRootDir = join(repoRoot, ".slab", "e2e")
/** Server-log level for the stack. `info` already brackets every turn phase
 * (LLM stream start/done, tool-call parse, approval required/resolved, shell
 * ladder, thread completed); bump to `debug` for single-file deep dives. */
const e2eLogLevel = process.env.SLAB_E2E_LOG_LEVEL ?? "info"
/** When "1", the settings document enables `agent.debug` so the agent trace
 * sink mirrors full `agent_llm_request` payloads (messages + tool schemas) into
 * server stdout — shows exactly what the model received. */
const e2eAgentDebug = process.env.SLAB_E2E_AGENT_DEBUG === "1"
const serverLogLabel = "slab-server"
const keptLogRunDirs = 5
const runtimeLibDir = join(repoRoot, "bin/slab-app/src-tauri/resources/libs")
const modelPackDir = join(repoRoot, "models", "dist")
const processStartSkewMs = 1_000
const serverReadinessTimeoutMs = 600_000
const uiReadinessTimeoutMs = 180_000
const modelDownloadTaskTimeoutMs = 1_800_000
const defaultTaskTimeoutMs = 900_000
const taskPollIntervalMs = 1_000
const defaultEventuallyTimeoutMs = 30_000
const defaultEventuallyIntervalMs = 250
const managedProcessStopTimeoutMs = 12_000
const devLogRingLimit = 500

export async function createE2eEnvironment(
  options: { memories?: boolean } = {}
): Promise<E2eRuntime> {
  const serverPort = await reserveTcpPort()
  const uiPort = await reserveTcpPort()
  const serverBind = `127.0.0.1:${serverPort}`
  const serverBaseUrl = `http://${serverBind}`
  const uiBaseUrl = `http://127.0.0.1:${uiPort}`
  const corsOrigins = e2eCorsOrigins(uiBaseUrl, uiPort)

  mkdirSync(persistentE2eRootDir, { recursive: true })
  const rootDir = mkdtempSync(join(persistentE2eRootDir, "run-"))
  const logsDir = join(persistentE2eRootDir, "logs", basename(rootDir))
  mkdirSync(logsDir, { recursive: true })
  pruneOldLogRunDirs()
  const settingsDir = join(rootDir, "config")
  const modelConfigDir = join(settingsDir, "models")
  const pluginsDir = join(rootDir, "plugins")
  const sessionStateDir = join(rootDir, "sessions")
  const workspaceRoot = join(rootDir, "workspace")
  const workspaceSlabDir = join(workspaceRoot, ".slab")
  const settingsPath = join(settingsDir, "settings.json")
  const settingsOverlayPath = join(workspaceSlabDir, "settings.json")
  const databasePath = join(rootDir, "slab.db")

  for (const dir of [
    settingsDir,
    modelConfigDir,
    pluginsDir,
    sessionStateDir,
    workspaceSlabDir,
    workspaceRoot,
  ]) {
    mkdirSync(dir, { recursive: true })
  }

  writeFileSync(join(workspaceRoot, "README.md"), "# Slab E2E Workspace\n", "utf8")
  // Real cloud providers (registry incl. API keys) sourced from the user's
  // app_home settings — inert for local runs (nothing selects a cloud model)
  // and the only way a cloud-mode stack can reach the real provider: the
  // `--settings-path` document is isolated from app_home by design.
  const appHomeProviders = readAppHomeProviders()
  // Memory pipeline stack (memory-scripted suite): enable the agent memory
  // pipeline against a per-run memory root. Every other stack keeps the
  // historical `enabled: false` (the pipeline would otherwise spawn phase2
  // consolidation subagents behind every root turn).
  const agentMemories = options.memories
    ? { enabled: true, memoryRoot: join(rootDir, "memories"), model: "slab-llama" }
    : undefined
  writeSettingsDocument(settingsPath, {
    corsOrigins,
    databaseUrl: sqliteUrlForPath(databasePath),
    modelConfigDir,
    pluginsDir,
    providers: appHomeProviders,
    serverBind,
    sessionStateDir,
    ...(agentMemories ? { agentMemories } : {}),
  })
  writeSettingsDocument(settingsOverlayPath, {
    corsOrigins,
    databaseUrl: sqliteUrlForPath(databasePath),
    modelConfigDir,
    pluginsDir,
    providers: appHomeProviders,
    serverBind,
    sessionStateDir,
    ...(agentMemories ? { agentMemories } : {}),
  })

  return {
    databasePath,
    databaseUrl: sqliteUrlForPath(databasePath),
    e2eRootDir: persistentE2eRootDir,
    logsDir,
    llmMode: e2eLlmMode,
    modelConfigDir,
    pluginsDir,
    repoRoot,
    rootDir,
    serverBaseUrl,
    serverBind,
    serverLogPath: join(logsDir, `${serverLogLabel}.log`),
    serverPort,
    sessionStateDir,
    settingsOverlayPath,
    settingsPath,
    uiBaseUrl,
    uiPort,
    workspaceRoot,
  }
}

let sidecarBuildPromise: Promise<void> | undefined

/** Logs dir of the run this vitest worker is testing against; set by the
 * failure-diagnostics setup file (which reads the injected endpoints) so UI
 * helpers can mirror browser console output without threading the runtime
 * through every call site. Undefined when no context was provided. */
let diagnosticsLogsDir: string | undefined

export function setDiagnosticsLogsDir(logsDir: string | undefined): void {
  diagnosticsLogsDir = logsDir
}

export function getDiagnosticsLogsDir(): string | undefined {
  return diagnosticsLogsDir
}

/** Keeps only the newest `keptLogRunDirs` run-log dirs under
 * `.slab/e2e/logs/` so post-mortem traces persist across teardowns without
 * growing unboundedly. */
function pruneOldLogRunDirs(): void {
  const logsRoot = join(persistentE2eRootDir, "logs")
  let names: string[]
  try {
    names = readdirSync(logsRoot)
  } catch {
    return
  }

  const dated = names
    .map((name) => {
      try {
        return { name, mtimeMs: statSync(join(logsRoot, name)).mtimeMs }
      } catch {
        return null
      }
    })
    .filter((entry): entry is { name: string; mtimeMs: number } => entry !== null)
    .toSorted((left, right) => right.mtimeMs - left.mtimeMs)

  for (const stale of dated.slice(keptLogRunDirs)) {
    rmSync(join(logsRoot, stale.name), { force: true, recursive: true })
  }
}

/** Best-effort bounded tail reader: returns up to `maxBytes` from the end of
 * `path` without loading the whole (potentially very large) log into memory. */
export async function readFileTail(path: string, maxBytes: number): Promise<string> {
  const { size } = statSync(path)
  const start = Math.max(0, size - maxBytes)
  const stream = createReadStream(path, { encoding: "utf8", start })
  let text = ""
  stream.on("data", (chunk: string) => {
    text += chunk
  })
  await new Promise<void>((resolveDone, reject) => {
    stream.once("end", () => resolveDone())
    stream.once("error", reject)
  })
  return text
}

/** Append-only mirror of a dev child's stdio to `logsDir/<label>.log`. The
 * in-memory ring buffer (for `formatDevLogs`) is kept separately. */
type DevLogSink = {
  write: (label: string, chunk: Buffer | string) => void
  close: () => Promise<void>
}

function createDevLogSink(logsDir: string): DevLogSink {
  const streams = new Map<string, WriteStream>()
  return {
    write(label, chunk) {
      let stream = streams.get(label)
      if (!stream) {
        stream = createWriteStream(join(logsDir, `${label}.log`), { flags: "a" })
        streams.set(label, stream)
      }
      stream.write(chunk)
    },
    close() {
      const pending = [...streams.values()].map(
        (stream) =>
          new Promise<void>((resolveClosed) => {
            stream.end(() => resolveClosed())
          })
      )
      streams.clear()
      return Promise.all(pending).then(() => undefined)
    },
  }
}

/**
 * Ensure the three sidecar binaries the fullstack e2e stack needs exist in
 * `target/debug/`: `slab-server` plus its `managed_children` siblings
 * `slab-runtime` and `slab-js-runtime` (slab-server resolves those as siblings
 * next to its own exe via `resolve_sibling_sidecar_exe`). This mirrors
 * `dev:desktop`'s `build:sidecars` prefix so `bun run test:e2e` is self-sufficient:
 * no manual pre-build required, and a stale binary is rebuilt (cargo incremental
 * makes an up-to-date build a near no-op). Memoized per process.
 */
export async function ensureSidecarBinariesBuilt(repoRootPath: string): Promise<void> {
  if (!sidecarBuildPromise) {
    sidecarBuildPromise = runSidecarBuild(repoRootPath)
  }
  return sidecarBuildPromise
}

async function runSidecarBuild(repoRootPath: string): Promise<void> {
  // Synchronous: the stack cannot start until the binaries exist. When the npm
  // `build:sidecars:e2e` step already built them this is a cargo fingerprint
  // check (~seconds); run directly via vitest it performs a fresh build.
  execFileSync(
    "bun",
    [
      "./scripts/cargo/run.ts",
      "build",
      "-p",
      "slab-server",
      "-p",
      "slab-runtime",
      "-p",
      "slab-js-runtime",
    ],
    {
      cwd: repoRootPath,
      stdio: "inherit",
    }
  )
}

export async function startE2eRuntime(
  testEnv: E2eRuntime
): Promise<ManagedProcess> {
  await ensureSidecarBinariesBuilt(testEnv.repoRoot)
  await assertTcpPortAvailable(testEnv.serverPort, "slab-server")
  await assertTcpPortAvailable(testEnv.uiPort, "desktop Vite")

  const logs: string[] = []
  const startedAt = new Date(Date.now() - processStartSkewMs)
  const cargoShimPath = installCargoShim(testEnv.rootDir)
  const commonEnv: NodeJS.ProcessEnv = {
    ...process.env,
    BROWSER: "none",
    CARGO: cargoShimPath,
    NO_COLOR: "1",
    SLAB_BIND: testEnv.serverBind,
    // Bound to SLAB_E2E_CONCURRENCY (default 2) so the runtime's LLM
    // backend_capacity matches the vitest maxWorkers — excess turns otherwise
    // hit the 30s GPU-acquire timeout and fail. The model loads once; this only
    // sets how many concurrent inference sequences the n_ctx budget serves.
    SLAB_BACKEND_CAPACITY: String(process.env.SLAB_E2E_CONCURRENCY ?? 2),
    SLAB_CORS_ORIGINS: e2eCorsOrigins(testEnv.uiBaseUrl, testEnv.uiPort).join(","),
    SLAB_DATABASE_URL: testEnv.databaseUrl,
    SLAB_ENABLE_SWAGGER: "true",
    SLAB_LOG: e2eLogLevel,
    SLAB_MODEL_CONFIG_DIR: testEnv.modelConfigDir,
    SLAB_PLUGINS_DIR: testEnv.pluginsDir,
    SLAB_SESSION_STATE_DIR: testEnv.sessionStateDir,
    SLAB_SETTINGS_OVERLAY_PATH: testEnv.settingsOverlayPath,
    SLAB_SETTINGS_PATH: testEnv.settingsPath,
    SLAB_WORKSPACE_ROOT: testEnv.workspaceRoot,
    VITE_API_BASE_URL: testEnv.uiBaseUrl,
    VITE_API_PROXY_TARGET: testEnv.serverBaseUrl,
  }
  prependToPath(commonEnv, dirname(cargoShimPath))
  delete commonEnv.RUSTC_WRAPPER
  delete commonEnv.SLAB_E2E_MODE

  const logSink = createDevLogSink(testEnv.logsDir)
  const children: ManagedChild[] = []
  const server = spawnSlabServer(testEnv, commonEnv)
  children.push({ child: server, label: serverLogLabel })
  rememberOutput(serverLogLabel, server, logs, logSink)

  const processHandle = {
    logs,
    stop: async () => {
      await stopManagedChildren(children, logs, testEnv.repoRoot, startedAt)
      await logSink.close()
    },
  }

  try {
    await waitForHttpOk(
      `${testEnv.serverBaseUrl}/health`,
      "slab-server health",
      server,
      logs,
      serverReadinessTimeoutMs
    )

    const vite = spawn("bun", [
      "run",
      "--cwd",
      "packages/slab-desktop",
      "dev",
      "--host",
      "127.0.0.1",
      "--port",
      String(testEnv.uiPort),
      "--strictPort",
      "true",
    ], {
      cwd: testEnv.repoRoot,
      env: commonEnv,
      stdio: "pipe",
    })
    children.push({ child: vite, label: "desktop-vite" })
    rememberOutput("desktop-vite", vite, logs, logSink)

    await waitForHttpOk(testEnv.uiBaseUrl, "desktop dev UI", vite, logs, uiReadinessTimeoutMs)
    return processHandle
  } catch (error) {
    await processHandle.stop().catch(() => {})
    throw error
  }
}

/**
 * Scripted-LMM variant of the stack for the subagent delegation suite: same
 * server/Vite topology as [`startE2eRuntime`] but booted with
 * `SLAB_E2E_MODE=1` so the debug-build `ServerLlmAdapter` returns canned
 * prompt-keyed responses (parent turns follow `subagent-e2e/…` markers, child
 * turns the fixed objective/steering/notification prefixes). The LlmPort
 * short-circuits before any runtime model is consulted, so NO model is
 * imported/loaded — the harness accepts the client-sent model id as-is.
 */
export async function startScriptedE2eRuntime(
  testEnv: E2eRuntime
): Promise<ManagedProcess> {
  await ensureSidecarBinariesBuilt(testEnv.repoRoot)
  await assertTcpPortAvailable(testEnv.serverPort, "slab-server (scripted)")
  await assertTcpPortAvailable(testEnv.uiPort, "desktop Vite (scripted)")

  const logs: string[] = []
  const startedAt = new Date(Date.now() - processStartSkewMs)
  const cargoShimPath = installCargoShim(testEnv.rootDir)
  const commonEnv: NodeJS.ProcessEnv = {
    ...process.env,
    BROWSER: "none",
    CARGO: cargoShimPath,
    NO_COLOR: "1",
    SLAB_BIND: testEnv.serverBind,
    SLAB_CORS_ORIGINS: e2eCorsOrigins(testEnv.uiBaseUrl, testEnv.uiPort).join(","),
    SLAB_DATABASE_URL: testEnv.databaseUrl,
    SLAB_E2E_MODE: "1",
    SLAB_ENABLE_SWAGGER: "true",
    SLAB_LOG: e2eLogLevel,
    SLAB_MODEL_CONFIG_DIR: testEnv.modelConfigDir,
    SLAB_PLUGINS_DIR: testEnv.pluginsDir,
    SLAB_SESSION_STATE_DIR: testEnv.sessionStateDir,
    SLAB_SETTINGS_OVERLAY_PATH: testEnv.settingsOverlayPath,
    SLAB_SETTINGS_PATH: testEnv.settingsPath,
    SLAB_WORKSPACE_ROOT: testEnv.workspaceRoot,
    VITE_API_BASE_URL: testEnv.uiBaseUrl,
    VITE_API_PROXY_TARGET: testEnv.serverBaseUrl,
  }
  prependToPath(commonEnv, dirname(cargoShimPath))
  delete commonEnv.RUSTC_WRAPPER

  const logSink = createDevLogSink(testEnv.logsDir)
  const children: ManagedChild[] = []
  const server = spawnSlabServer(testEnv, commonEnv)
  children.push({ child: server, label: serverLogLabel })
  rememberOutput(serverLogLabel, server, logs, logSink)

  const processHandle = {
    logs,
    stop: async () => {
      await stopManagedChildren(children, logs, testEnv.repoRoot, startedAt)
      await logSink.close()
    },
  }

  try {
    await waitForHttpOk(
      `${testEnv.serverBaseUrl}/health`,
      "slab-server health (scripted)",
      server,
      logs,
      120_000
    )

    const vite = spawn("bun", [
      "run",
      "--cwd",
      "packages/slab-desktop",
      "dev",
      "--host",
      "127.0.0.1",
      "--port",
      String(testEnv.uiPort),
      "--strictPort",
      "true",
    ], {
      cwd: testEnv.repoRoot,
      env: commonEnv,
      stdio: "pipe",
    })
    children.push({ child: vite, label: "desktop-vite" })
    rememberOutput("desktop-vite", vite, logs, logSink)

    await waitForHttpOk(testEnv.uiBaseUrl, "desktop dev UI (scripted)", vite, logs, uiReadinessTimeoutMs)
    return processHandle
  } catch (error) {
    await processHandle.stop().catch(() => {})
    throw error
  }
}

export async function completeSetup(baseUrl: string): Promise<void> {
  await requestJson<Schema["SetupStatusResponse"]>(baseUrl, "/v1/setup/complete", {
    json: { initialized: true } satisfies Schema["CompleteSetupRequest"],
    method: "POST",
  })
}

export async function bootstrapLocalModel(
  baseUrl: string,
  options: LocalModelBootstrapOptions
): Promise<UnifiedModelResponse> {
  await completeSetup(baseUrl)
  await importLocalModelPack(baseUrl, options.modelId)

  let model = await selectModelConfigVariant(
    baseUrl,
    options.modelId,
    options.selectedVariantId,
    options.selectedPresetId
  )

  model = await ensureModelDownloaded(baseUrl, model.id)

  if (options.load ?? true) {
    await requestJson<Schema["ModelStatusResponse"]>(baseUrl, "/v1/models/load", {
      json: { model_id: model.id } satisfies Schema["LoadModelRequest"],
      method: "POST",
    })
  }

  if (options.selectForAssistant ?? true) {
    await selectAssistantModel(baseUrl, model.id)
  }

  return model
}

/** Cloud counterpart of [`bootstrapLocalModel`] for `SLAB_E2E_LLM=cloud`:
 * no pack import and no model load — the curated catalog rows appear as soon
 * as the server applies the merged providers registry. Waits for the GLM
 * flagship entry (provider-id agnostic), selects it for the assistant (the
 * same `zustand:header-ui` slot the UI picker writes), and returns it. */
export async function bootstrapCloudModel(baseUrl: string): Promise<UnifiedModelResponse> {
  await completeSetup(baseUrl)

  const model = await eventually(
    `curated cloud catalog exposes ${CLOUD_MODEL_REMOTE_ID}`,
    async () => {
      const models = await requestJson<UnifiedModelResponse[]>(
        baseUrl,
        "/v1/models?capability=chat_generation"
      )
      return (
        models.find(
          (entry) => entry.kind === "cloud" && entry.spec.remote_model_id === CLOUD_MODEL_REMOTE_ID
        ) ?? null
      )
    },
    60_000
  )

  await selectAssistantModel(baseUrl, model.id)
  return model
}

export async function importLocalModelPack(
  baseUrl: string,
  modelId: LocalModelBootstrapOptions["modelId"]
): Promise<UnifiedModelResponse> {
  return importModelPack(baseUrl, modelId)
}

export async function selectModelConfigVariant(
  baseUrl: string,
  modelId: string,
  selectedVariantId: LocalModelBootstrapOptions["selectedVariantId"],
  selectedPresetId = "default"
): Promise<UnifiedModelResponse> {
  return requestJson<UnifiedModelResponse>(
    baseUrl,
    `/v1/models/${encodeURIComponent(modelId)}/config-selection`,
    {
      json: {
        selected_preset_id: selectedPresetId,
        selected_variant_id: selectedVariantId,
      } satisfies Schema["UpdateModelConfigSelectionRequest"],
      method: "PUT",
    }
  )
}

export async function getModel(baseUrl: string, modelId: string): Promise<UnifiedModelResponse> {
  return requestJson<UnifiedModelResponse>(baseUrl, `/v1/models/${encodeURIComponent(modelId)}`)
}

export async function ensureModelDownloaded(
  baseUrl: string,
  modelId: string
): Promise<UnifiedModelResponse> {
  const current = await getModel(baseUrl, modelId)
  if (modelHasLocalPath(current)) {
    return current
  }

  const accepted = await requestJson<Schema["OperationAcceptedResponse"]>(
    baseUrl,
    "/v1/models/download",
    {
      json: { model_id: modelId } satisfies Schema["DownloadModelRequest"],
      method: "POST",
    }
  )
  await waitForTaskSucceeded(baseUrl, accepted.operation_id, modelDownloadTaskTimeoutMs)

  const downloaded = await getModel(baseUrl, modelId)
  if (!modelHasLocalPath(downloaded)) {
    throw new Error(`Model ${modelId} download succeeded, but local_path is still empty.`)
  }
  return downloaded
}

export async function waitForTaskSucceeded(
  baseUrl: string,
  taskId: string,
  timeoutMs = defaultTaskTimeoutMs
): Promise<TaskResponse> {
  return eventually(
    `task ${taskId} succeeded`,
    async () => {
      const task = await requestJson<TaskResponse>(baseUrl, `/v1/tasks/${encodeURIComponent(taskId)}`)
      if (task.status === "succeeded") {
        return task
      }
      if (isFailedTaskStatus(task.status)) {
        throw new Error(
          `Task ${taskId} ended with ${task.status}: ${task.error_msg ?? "no error message"}`
        )
      }
      return null
    },
    timeoutMs,
    taskPollIntervalMs
  )
}

export async function selectAssistantModel(baseUrl: string, modelId: string): Promise<void> {
  const state = (await getPersistedUiState<{ selections?: Record<string, string> }>(
    baseUrl,
    "zustand:header-ui"
  )) ?? { selections: {} }

  await putPersistedUiState(baseUrl, "zustand:header-ui", {
    ...state,
    selections: {
      ...state.selections,
      "assistant:model": modelId,
    },
  })
}

export async function selectAssistantSession(
  baseUrl: string,
  sessionId: string,
  sessionName?: string
): Promise<void> {
  const state = (await getPersistedUiState<{
    currentSessionId?: string
    deepThink?: boolean
    sessionLabels?: Record<string, string>
  }>(baseUrl, "zustand:assistant-ui")) ?? {}

  await putPersistedUiState(baseUrl, "zustand:assistant-ui", {
    ...state,
    currentSessionId: sessionId,
    deepThink: false,
    sessionLabels: sessionName
      ? {
          ...state.sessionLabels,
          [sessionId]: sessionName,
        }
      : state.sessionLabels,
  })
}

export async function restoreSession(
  baseUrl: string,
  sessionId: string
): Promise<AgentSessionRestored> {
  return requestJson<AgentSessionRestored>(
    baseUrl,
    `/v1/sessions/${encodeURIComponent(sessionId)}/agent-history`
  )
}

export async function listSessions(baseUrl: string): Promise<SessionResponse[]> {
  return requestJson<SessionResponse[]>(baseUrl, "/v1/sessions")
}

export async function createSession(baseUrl: string, name?: string): Promise<SessionResponse> {
  const session = await requestJson<SessionResponse>(baseUrl, "/v1/sessions", {
    json: {} satisfies Schema["CreateSessionRequest"],
    method: "POST",
  })
  if (!name) {
    return session
  }
  return requestJson<SessionResponse>(baseUrl, `/v1/sessions/${encodeURIComponent(session.id)}`, {
    json: { name } satisfies Schema["UpdateSessionRequest"],
    method: "PUT",
  })
}

export async function getPersistedUiState<T>(baseUrl: string, key: string): Promise<T | null> {
  const response = await fetch(`${baseUrl}/v1/ui-state/${encodeURIComponent(key)}`)
  if (response.status === 404) {
    return null
  }
  if (!response.ok) {
    throw new Error(`GET /v1/ui-state/${key} failed with ${response.status}: ${await response.text()}`)
  }
  const body = (await response.json()) as UiStateValueResponse
  const persisted = JSON.parse(body.value) as { state?: T }
  return persisted.state ?? null
}

export async function putPersistedUiState<T>(
  baseUrl: string,
  key: string,
  state: T
): Promise<void> {
  await requestJson<UiStateValueResponse>(baseUrl, `/v1/ui-state/${encodeURIComponent(key)}`, {
    json: {
      value: JSON.stringify({
        state,
        version: 0,
      }),
    } satisfies Schema["UpdateUiStateRequest"],
    method: "PUT",
  })
}

export async function requestJson<T>(
  baseUrl: string,
  path: string,
  init: JsonRequestInit = {}
): Promise<T> {
  const headers = new Headers(init.headers)
  if (init.json !== undefined && !headers.has("content-type")) {
    headers.set("content-type", "application/json")
  }

  const response = await fetch(`${baseUrl}${path}`, {
    ...init,
    body: init.json === undefined ? undefined : JSON.stringify(init.json),
    headers,
  })
  const text = await response.text()
  const body = text ? (JSON.parse(text) as T) : (undefined as T)

  if (!response.ok) {
    throw new Error(`${init.method ?? "GET"} ${path} failed with ${response.status}: ${text}`)
  }

  return body
}

export async function eventually<T>(
  label: string,
  assertion: () => Promise<T | false | null | undefined> | T | false | null | undefined,
  timeoutMs = defaultEventuallyTimeoutMs,
  intervalMs = defaultEventuallyIntervalMs
): Promise<T> {
  const deadline = Date.now() + timeoutMs
  let lastError: unknown

  while (Date.now() < deadline) {
    try {
      // eslint-disable-next-line no-await-in-loop
      const result = await assertion()
      if (result) {
        return result
      }
    } catch (error) {
      lastError = error
    }

    // eslint-disable-next-line no-await-in-loop
    await delay(intervalMs)
  }

  const suffix = lastError instanceof Error ? ` Last error: ${lastError.message}` : ""
  throw new Error(`${label} timed out after ${timeoutMs}ms.${suffix}`)
}

export function cleanupE2eEnvironment(testEnv: E2eRuntime | undefined): void {
  if (testEnv?.rootDir) {
    rmSync(testEnv.rootDir, { force: true, recursive: true })
  }
}

export function formatDevLogs(logs: string[]): string {
  return logs.length > 0 ? `\nRecent output:\n${logs.join("\n")}` : ""
}

async function importModelPack(baseUrl: string, modelId: string): Promise<UnifiedModelResponse> {
  const packPath = join(modelPackDir, `${modelId}.slab`)
  if (!existsSync(packPath)) {
    throw new Error(`Missing model pack ${packPath}. Run bun run gen:model-packs.`)
  }

  const bytes = readFileSync(packPath)
  const body = new FormData()
  body.set("file", new File([bytes], `${modelId}.slab`))

  const response = await fetch(`${baseUrl}/v1/models/import-pack`, {
    body,
    method: "POST",
  })
  const text = await response.text()
  if (!response.ok) {
    throw new Error(`POST /v1/models/import-pack failed with ${response.status}: ${text}`)
  }
  return JSON.parse(text) as UnifiedModelResponse
}

function modelHasLocalPath(model: UnifiedModelResponse): boolean {
  return model.status === "ready" && typeof model.spec.local_path === "string" && model.spec.local_path.length > 0
}

function isFailedTaskStatus(status: string): boolean {
  return status === "failed" || status === "cancelled" || status === "interrupted"
}

/** Browser origins the e2e UI is served from. The dev shells sit on fixed ports
 * that the gateway's built-in origin list names; this stack's Vite listens on a
 * random one, so the origin has to be declared through the configured list —
 * the gateway refuses a WebSocket whose `Origin` names neither. */
function e2eCorsOrigins(uiBaseUrl: string, uiPort: number): string[] {
  return [uiBaseUrl, `http://localhost:${uiPort}`]
}

function writeSettingsDocument(
  path: string,
  options: {
    agentMemories?: { enabled: boolean; memoryRoot?: string; model?: string }
    corsOrigins: string[]
    databaseUrl: string
    modelConfigDir: string
    pluginsDir: string
    providers?: Record<string, unknown>
    serverBind: string
    sessionStateDir: string
  }
): void {
  writeFileSync(
    path,
    `${JSON.stringify(
      {
        $schema: setupSchemaUrl,
        schema_version: 2,
        ...(options.providers ? { providers: options.providers } : {}),
        agent: {
          debug: e2eAgentDebug,
          hooks: {
            enabled: false,
            scripts: [],
          },
          memories: options.agentMemories
            ? {
                enabled: options.agentMemories.enabled,
                ...(options.agentMemories.model ? { model: options.agentMemories.model } : {}),
                ...(options.agentMemories.memoryRoot
                  ? { memory_root: options.agentMemories.memoryRoot }
                  : {}),
              }
            : {
                enabled: false,
              },
          tools: {
            mcp: {
              enabled: false,
              servers: [],
            },
            websearch: {
              default_provider: "duckduckgo",
            },
          },
        },
        database: {
          url: options.databaseUrl,
        },
        general: {
          language: "en-US",
        },
        logging: {
          json: false,
          level: e2eLogLevel,
        },
        models: {
          config_dir: options.modelConfigDir,
        },
        plugin: {
          install_dir: options.pluginsDir,
        },
        runtime: {
          mode: "managed_children",
          transport: "ipc",
          sessions: {
            state_dir: options.sessionStateDir,
          },
          ggml: {
            backends: {
              diffusion: { enabled: false },
              // Pinned (not "auto"): the VRAM-aware auto formula is
              // architecture-unaware and resolves to ~5120 on a 16GB card for
              // Qwen3.5-9B-Q8 — the agent system prompt + tool schemas +
              // reasoning generation overflow that mid-stream ("context
              // capacity exceeded"), failing every agentic e2e turn. The
              // actual KV cost at 16384 cells is ~512MB (160MB @ 5120, GQA
              // 8-layer), comfortably within free VRAM alongside the ~9.5GB
              // weights; pinning keeps the suite deterministic regardless of
              // ambient VRAM drift.
              llama: { enabled: true, context_length: 16384 },
              whisper: { enabled: false },
            },
          },
          candle: { enabled: false },
          onnx: { enabled: false },
        },
        server: {
          address: options.serverBind,
          cors: {
            allowed_origins: options.corsOrigins,
          },
          swagger: {
            enabled: true,
          },
        },
        telemetry: {
          enabled: false,
        },
        tools: {
          ffmpeg: {
            auto_download: false,
            enabled: false,
          },
        },
      },
      null,
      2
    )}\n`,
    "utf8"
  )
}

async function reserveTcpPort(): Promise<number> {
  return new Promise((resolvePort, reject) => {
    const server = createServer()
    server.once("error", reject)
    server.listen(0, "127.0.0.1", () => {
      const address = server.address()
      if (!address || typeof address === "string") {
        server.close(() => reject(new Error("Unable to reserve a TCP port.")))
        return
      }
      const { port } = address
      server.close((error) => {
        if (error) {
          reject(error)
          return
        }
        resolvePort(port)
      })
    })
  })
}

async function assertTcpPortAvailable(port: number, label: string): Promise<void> {
  await assertTcpPortAvailableOnHost(port, label, "127.0.0.1")
}

async function assertTcpPortAvailableOnHost(port: number, label: string, host: string): Promise<void> {
  await new Promise<void>((resolveAvailable, reject) => {
    const probe = createServer()
    probe.once("error", () => {
      reject(
        new Error(
          `${label} port ${host}:${port} is already in use. Stop the existing dev process before running bun run test:e2e.`
        )
      )
    })
    probe.listen(port, host, () => {
      probe.close((error) => {
        if (error) {
          reject(error)
          return
        }
        resolveAvailable()
      })
    })
  })
}

function sqliteUrlForPath(path: string): string {
  const normalized = path.replaceAll("\\", "/")
  return normalized.startsWith("/") ? `sqlite://${normalized}?mode=rwc` : `sqlite:///${normalized}?mode=rwc`
}

/** Tauri app-data dir (identifier `cn.cyberhan.slab`, see
 * bin/slab-app/src-tauri/tauri.conf.json) resolved per-platform the way the
 * desktop shell does. Only used to source the user's real `providers`
 * registry for cloud-mode e2e runs. */
function appHomeDir(): string | undefined {
  if (process.platform === "win32") {
    return process.env.APPDATA ? join(process.env.APPDATA, "cn.cyberhan.slab") : undefined
  }
  const home = process.env.HOME ?? ""
  if (!home) {
    return undefined
  }
  if (process.platform === "darwin") {
    return join(home, "Library", "Application Support", "cn.cyberhan.slab")
  }
  return join(process.env.XDG_DATA_HOME || join(home, ".local", "share"), "cn.cyberhan.slab")
}

/** Best-effort read of the app_home settings document's `providers` section
 * (the user's real cloud providers incl. API keys). Cloud-mode e2e merges
 * this into the generated run settings so the ephemeral stack can reach the
 * real provider; the key never enters env vars, the repo, or logs (the run
 * dir is wiped by teardown). Returns undefined when no app_home settings or
 * no providers section exists; never throws — local runs must not depend on
 * it. */
function readAppHomeProviders(): Record<string, unknown> | undefined {
  const dir = appHomeDir()
  if (!dir) {
    return undefined
  }
  try {
    const document = JSON.parse(
      readFileSync(join(dir, "settings.json"), "utf8")
    ) as Record<string, unknown>
    const { providers } = document
    if (providers && typeof providers === "object" && !Array.isArray(providers)) {
      return providers as Record<string, unknown>
    }
  } catch {
    // No app_home settings.json (or unreadable/invalid) — nothing to merge.
  }
  return undefined
}

function spawnSlabServer(
  testEnv: E2eRuntime,
  env: NodeJS.ProcessEnv
): ChildProcessWithoutNullStreams {
  const args = [
    "--database-url",
    testEnv.databaseUrl,
    "--settings-path",
    testEnv.settingsPath,
    "--settings-overlay-path",
    testEnv.settingsOverlayPath,
    "--workspace-root",
    testEnv.workspaceRoot,
    "--model-config-dir",
    testEnv.modelConfigDir,
    "--session-state-dir",
    testEnv.sessionStateDir,
    "--plugins-dir",
    testEnv.pluginsDir,
    "--lib-dir",
    runtimeLibDir,
    "--log",
    e2eLogLevel,
    "--shutdown-on-stdin-close",
  ]
  const exe = join(
    testEnv.repoRoot,
    "target",
    "debug",
    process.platform === "win32" ? "slab-server.exe" : "slab-server"
  )

  if (existsSync(exe)) {
    return spawn(exe, args, {
      cwd: testEnv.repoRoot,
      env,
      stdio: "pipe",
    })
  }

  return spawn("bun", [
    "./scripts/cargo/run.ts",
    "run",
    "-p",
    "slab-server",
    "--bin",
    "slab-server",
    "--",
    ...args,
  ], {
    cwd: testEnv.repoRoot,
    env,
    stdio: "pipe",
  })
}

function rememberOutput(
  label: string,
  child: ChildProcessWithoutNullStreams,
  logs: string[],
  sink?: DevLogSink
): void {
  const remember = (chunk: Buffer | string) => {
    if (sink) {
      sink.write(label, chunk)
    }
    for (const line of String(chunk).split(/\r?\n/)) {
      if (!line.trim()) {
        continue
      }
      logs.push(`[${label}] ${line}`)
      if (logs.length > devLogRingLimit) {
        logs.shift()
      }
    }
  }

  child.stdout.on("data", remember)
  child.stderr.on("data", remember)
}

function installCargoShim(rootDir: string): string {
  const shimDir = join(rootDir, "bin")
  mkdirSync(shimDir, { recursive: true })

  const realCargo = findCargoExecutable()
  if (process.platform === "win32") {
    const shimPath = join(shimDir, "cargo.cmd")
    writeFileSync(
      shimPath,
      `@echo off\r\n"${realCargo}" --config "build.rustc-wrapper=''" %*\r\n`,
      "utf8"
    )
    return shimPath
  }

  const shimPath = join(shimDir, "cargo")
  writeFileSync(
    shimPath,
    `#!/bin/sh\nexec "${realCargo}" --config "build.rustc-wrapper=''" "$@"\n`,
    "utf8"
  )
  chmodSync(shimPath, 0o755)
  return shimPath
}

function findCargoExecutable(): string {
  const command = process.platform === "win32" ? "where.exe" : "which"
  const output = execFileSync(command, ["cargo"], { encoding: "utf8" })
  const cargoPath = output
    .split(/\r?\n/)
    .map((line) => line.trim())
    .find(Boolean)

  if (!cargoPath) {
    throw new Error("Unable to resolve cargo executable for E2E dev startup.")
  }

  return cargoPath
}

function prependToPath(env: NodeJS.ProcessEnv, entry: string): void {
  const pathKey = Object.keys(env).find((key) => key.toLowerCase() === "path") ?? "PATH"
  env[pathKey] = `${entry}${delimiter}${env[pathKey] ?? ""}`
}

async function waitForHttpOk(
  url: string,
  label: string,
  child: ChildProcessWithoutNullStreams,
  logs: string[],
  timeoutMs: number
): Promise<void> {
  await eventually(
    label,
    async () => {
      if (child.exitCode !== null) {
        throw new Error(`${label} process exited with ${child.exitCode}.${formatDevLogs(logs)}`)
      }

      try {
        const response = await fetch(url)
        return response.ok
      } catch {
        return false
      }
    },
    timeoutMs
  )
}

async function stopManagedChildren(
  children: ManagedChild[],
  logs: string[],
  rootPath: string,
  startedAt: Date
): Promise<void> {
  for (const child of children.toReversed()) {
    if (child.child.exitCode !== null) {
      continue
    }
    killProcessTree(child.child)
    // eslint-disable-next-line no-await-in-loop
    await waitForExit(child.child, managedProcessStopTimeoutMs).catch(() => {
      logs.push(`[${child.label}] timed out while stopping process ${child.child.pid}`)
    })
  }

  if (process.platform === "win32") {
    stopWindowsDevProcesses(rootPath, startedAt, [process.pid, process.ppid].filter(Boolean))
  }
}

function waitForExit(child: ChildProcessWithoutNullStreams, timeoutMs: number): Promise<void> {
  return new Promise((resolveExit, reject) => {
    if (child.exitCode !== null) {
      resolveExit()
      return
    }

    const timeout = setTimeout(() => {
      child.off("exit", onExit)
      reject(new Error(`Timed out waiting for process ${child.pid} to exit.`))
    }, timeoutMs)

    const onExit = () => {
      clearTimeout(timeout)
      resolveExit()
    }

    child.once("exit", onExit)
  })
}

function killProcessTree(child: ChildProcessWithoutNullStreams): void {
  if (child.pid === undefined || child.exitCode !== null) {
    return
  }

  if (process.platform === "win32") {
    try {
      execFileSync("taskkill", ["/pid", String(child.pid), "/t", "/f"], { stdio: "ignore" })
    } catch {
      return
    }
    return
  }

  child.kill("SIGKILL")
}

function stopWindowsDevProcesses(rootPath: string, startedAt: Date, protectedPids: number[]): void {
  const script = `
$started = [DateTimeOffset]::Parse(${JSON.stringify(startedAt.toISOString())}).LocalDateTime
$repo = ${JSON.stringify(rootPath)}
$protected = @(${protectedPids.join(",")})
Get-Process -ErrorAction SilentlyContinue |
  Where-Object {
    ($protected -notcontains $_.Id) -and
    $_.StartTime -ge $started -and
    (
      ($_.ProcessName -in @('slab-server', 'slab-js-runtime', 'slab-runtime', 'vite')) -and $_.Path -like "$repo*"
    )
  } |
  Stop-Process -Force -ErrorAction SilentlyContinue
`

  execFileSync("powershell.exe", ["-NoProfile", "-Command", script], { stdio: "ignore" })
}
