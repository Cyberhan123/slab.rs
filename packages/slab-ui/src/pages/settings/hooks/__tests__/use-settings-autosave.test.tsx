import { QueryClient, QueryClientProvider } from "@tanstack/react-query"
import { renderHook } from "vitest-browser-react"
import type { ReactNode } from "react"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"

import { setupSlabI18nMock } from "@slab/test-utils/mocks"

import type { SettingResponse } from "../../types"

// Controllable mutation so tests can resolve/reject the PUT on demand.
const mutation = {
  mutateAsync: vi.fn<(arg: unknown) => Promise<unknown>>(),
}

// Where the client's copy of the admin token is written.
const setLocalAdminToken = vi.hoisted(() => vi.fn<(token: string | null) => void>())

vi.mock("@slab/i18n", () => ({
  ...setupSlabI18nMock(),
  isAppLanguagePreference: () => false,
  applyAppLanguagePreference: vi.fn<() => unknown>(),
}))

vi.mock("@slab/api", () => ({
  default: { useMutation: () => mutation },
  getErrorMessage: (e: unknown) => (e instanceof Error ? e.message : String(e)),
  isApiError: () => false,
  setLocalAdminToken,
}))

import { useSettingsAutosave } from "../use-settings-autosave"

// Array-typed property → autoSaveDelay is 900ms and buildRequestBody returns
// { op: "set", value: draftValue } for an array draft.
const property = {
  pmid: "providers.registry",
  schema: { type: "array", default_value: [] },
  effective_value: [],
} as unknown as SettingResponse

// String-typed property with no default → autoSaveDelay is 650ms; a blank
// value is sent as `{ op: "unset" }`.
const adminTokenProperty = {
  pmid: "server.admin.token",
  schema: { type: "string", default_value: null },
  effective_value: null,
} as unknown as SettingResponse

const makePropertyMap = () => new Map([[property.pmid, property]])

function wrapper({ children }: { children: ReactNode }) {
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  return <QueryClientProvider client={queryClient}>{children}</QueryClientProvider>
}

/** The hook over a property map of exactly `properties`. */
async function renderFor(properties: SettingResponse[]) {
  const refetch = vi.fn<() => Promise<unknown>>().mockResolvedValue(undefined)
  const rendered = await renderHook(
    () =>
      useSettingsAutosave({
        propertyMap: new Map(properties.map((entry) => [entry.pmid, entry])),
        refetch,
      }),
    { wrapper },
  )
  return { ...rendered, refetch }
}

describe("useSettingsAutosave", () => {
  beforeEach(() => {
    vi.useFakeTimers()
    mutation.mutateAsync.mockReset()
    setLocalAdminToken.mockReset()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  it("marks the field saved and clears the draft after a successful PUT", async () => {
    mutation.mutateAsync.mockResolvedValue(undefined)
    const refetch = vi.fn<() => Promise<unknown>>().mockResolvedValue(undefined)
    const { result, act } = await renderHook(
      () => useSettingsAutosave({ propertyMap: makePropertyMap(), refetch }),
      { wrapper },
    )

    await act(async () => {
      result.current.setDraftValue(property, [{ foo: "bar" }])
    })
    expect(result.current.drafts[property.pmid]).toEqual([{ foo: "bar" }])
    expect(result.current.fieldStatuses[property.pmid]?.tone).toBe("dirty")

    await act(async () => {
      await vi.advanceTimersByTimeAsync(900)
    })

    expect(result.current.fieldStatuses[property.pmid]?.tone).toBe("saved")
    expect(result.current.drafts[property.pmid]).toBeUndefined()
    const { dirty, saving, error } = result.current.statusSummary
    expect(dirty + saving + error).toBe(0)
    expect(mutation.mutateAsync).toHaveBeenCalledOnce()
  })

  it("keeps the newer draft and stays dirty when a second edit lands mid-flight", async () => {
    // First PUT stays pending until we resolve it; the second save resolves fast.
    let resolveFirst!: (value: unknown) => void
    mutation.mutateAsync.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          resolveFirst = resolve
        }),
    )
    mutation.mutateAsync.mockResolvedValue(undefined)
    const refetch = vi.fn<() => Promise<unknown>>().mockResolvedValue(undefined)
    const { result, act } = await renderHook(
      () => useSettingsAutosave({ propertyMap: makePropertyMap(), refetch }),
      { wrapper },
    )

    await act(async () => {
      result.current.setDraftValue(property, [{ foo: "a" }])
    })
    // Fire the 900ms timer → saveDraft runs, the first PUT is in flight.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(900)
    })
    expect(result.current.fieldStatuses[property.pmid]?.tone).toBe("saving")

    // A newer edit lands WHILE the first PUT is still pending.
    await act(async () => {
      result.current.setDraftValue(property, [{ foo: "b" }])
    })
    expect(result.current.drafts[property.pmid]).toEqual([{ foo: "b" }])

    // First PUT resolves: the newer draft must survive and the field stay dirty.
    await act(async () => {
      resolveFirst(undefined)
      await vi.advanceTimersByTimeAsync(0)
    })

    expect(result.current.fieldStatuses[property.pmid]?.tone).toBe("dirty")
    expect(result.current.drafts[property.pmid]).toEqual([{ foo: "b" }])
  })

  it("marks the field error when the PUT rejects", async () => {
    mutation.mutateAsync.mockRejectedValue(new Error("boom"))
    const refetch = vi.fn<() => Promise<unknown>>().mockResolvedValue(undefined)
    const { result, act } = await renderHook(
      () => useSettingsAutosave({ propertyMap: makePropertyMap(), refetch }),
      { wrapper },
    )

    await act(async () => {
      result.current.setDraftValue(property, [{ foo: "a" }])
    })
    await act(async () => {
      await vi.advanceTimersByTimeAsync(900)
    })

    expect(result.current.fieldStatuses[property.pmid]?.tone).toBe("error")
    expect(result.current.fieldStatuses[property.pmid]?.message).toBe("boom")
  })
})

describe("useSettingsAutosave and the client's admin token", () => {
  beforeEach(() => {
    vi.useFakeTimers()
    mutation.mutateAsync.mockReset()
    mutation.mutateAsync.mockResolvedValue(undefined)
    setLocalAdminToken.mockReset()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  it("starts presenting the token once it is saved on the server", async () => {
    const { result, act } = await renderFor([adminTokenProperty])

    await act(async () => {
      result.current.setDraftValue(adminTokenProperty, "new-token")
    })
    expect(setLocalAdminToken).not.toHaveBeenCalled()

    await act(async () => {
      await vi.advanceTimersByTimeAsync(650)
    })

    expect(mutation.mutateAsync).toHaveBeenCalledExactlyOnceWith({
      params: { path: { pmid: "server.admin.token" } },
      body: { op: "set", value: "new-token" },
    })
    expect(setLocalAdminToken).toHaveBeenCalledExactlyOnceWith("new-token")
  })

  it("forgets the token once it is removed from the server", async () => {
    const { result, act } = await renderFor([adminTokenProperty])

    await act(async () => {
      await result.current.resetSetting(adminTokenProperty)
    })

    expect(mutation.mutateAsync).toHaveBeenCalledExactlyOnceWith({
      params: { path: { pmid: "server.admin.token" } },
      body: { op: "unset" },
    })
    expect(setLocalAdminToken).toHaveBeenCalledExactlyOnceWith(null)
  })

  it("leaves the client's token alone while the PUT has not succeeded", async () => {
    mutation.mutateAsync.mockRejectedValue(new Error("boom"))
    const { result, act } = await renderFor([adminTokenProperty])

    await act(async () => {
      result.current.setDraftValue(adminTokenProperty, "new-token")
    })
    await act(async () => {
      await vi.advanceTimersByTimeAsync(650)
    })

    expect(result.current.fieldStatuses[adminTokenProperty.pmid]?.tone).toBe("error")
    expect(setLocalAdminToken).not.toHaveBeenCalled()
  })

  it("leaves the client's token alone for every other setting", async () => {
    const { result, act } = await renderFor([property])

    await act(async () => {
      result.current.setDraftValue(property, [{ foo: "bar" }])
    })
    await act(async () => {
      await vi.advanceTimersByTimeAsync(900)
    })

    expect(result.current.fieldStatuses[property.pmid]?.tone).toBe("saved")
    expect(setLocalAdminToken).not.toHaveBeenCalled()
  })
})
