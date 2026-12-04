import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { renderHook } from "vitest-browser-react";
import type { ReactNode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest"

const { parsePluginPackManifestMock, installMutationMock } = vi.hoisted(() => ({
  parsePluginPackManifestMock: vi.fn<(file: File) => Promise<null>>(),
  installMutationMock: vi.fn<(variables: unknown) => Promise<unknown>>(),
}))

vi.mock("@slab/i18n", () => ({
  useTranslation: () => ({
    t: (key: string) => key,
  }),
}))

vi.mock("@slab/ui/hooks/use-header", () => ({
  useHeader: vi.fn<() => unknown>(),
}))

vi.mock("@slab/api", () => ({
  default: {
    useMutation: () => ({
      mutateAsync: installMutationMock,
      isPending: false,
    }),
    useQuery: () => ({
      data: [],
      error: null,
      isFetching: false,
      isLoading: false,
      refetch: vi.fn<() => Promise<void>>(),
    }),
  },
  getLocalizedErrorMessage: (error: unknown) =>
    error instanceof Error ? error.message : String(error),
  postFormData: vi.fn<(path: string, file: File) => Promise<unknown>>(),
}))

vi.mock("../../lib/plugin-manifest-preview", () => ({
  parsePluginPackManifest: parsePluginPackManifestMock,
}))

vi.mock("../../lib/plugin-runtime-client", () => ({
  connectPluginEvents: vi.fn<() => () => void>(() => () => {}),
}))

import { usePluginsPage } from "../use-plugins-page";

function wrapper({ children }: { children: ReactNode }) {
  const queryClient = new QueryClient({
    defaultOptions: {
      queries: { retry: false },
    },
  });
  return <QueryClientProvider client={queryClient}>{children}</QueryClientProvider>;
}

describe("usePluginsPage", () => {
  beforeEach(() => {
    installMutationMock.mockReset();
  });

  it("treats a null import preview as a reviewable parse failure", async () => {
    parsePluginPackManifestMock.mockResolvedValueOnce(null);
    const { result, act } = await renderHook(() => usePluginsPage(), { wrapper });

    await act(async () => {
      result.current.handleImportFileChange(new File(["not a zip"], "broken.plugin.slab"));
    });

    await vi.waitFor(() => expect(result.current.importPreviewFailed).toBe(true));
    expect(result.current.importPreview).toBeNull();
    expect(result.current.canImport).toBe(false);

    await act(() => {
      result.current.setHasReviewedPermissions(true);
    });

    expect(result.current.canImport).toBe(true);
  });

  it("keeps a URL install unavailable until the package SHA256 is filled in", async () => {
    const { result, act } = await renderHook(() => usePluginsPage(), { wrapper });

    await act(async () => {
      result.current.setUrlInstallPluginId("demo");
      result.current.setUrlInstallPackageUrl("https://example.com/demo.plugin.slab");
    });

    // The server refuses a URL install that carries no hash; offering the
    // button anyway would only hand the user a 400.
    expect(result.current.canInstallFromUrl).toBe(false);

    await act(async () => {
      await result.current.handleInstallFromUrl();
    });
    expect(installMutationMock).not.toHaveBeenCalled();

    await act(async () => {
      result.current.setUrlInstallPackageSha256(SHA256);
    });
    expect(result.current.canInstallFromUrl).toBe(true);
  });

  it("sends the package SHA256 with a URL install", async () => {
    installMutationMock.mockResolvedValue({ name: "Demo" });
    const { result, act } = await renderHook(() => usePluginsPage(), { wrapper });

    await act(async () => {
      result.current.setUrlInstallPluginId("demo");
      result.current.setUrlInstallPackageUrl("https://example.com/demo.plugin.slab");
      result.current.setUrlInstallPackageSha256(`  ${SHA256}  `);
    });

    await act(async () => {
      await result.current.handleInstallFromUrl();
    });

    expect(installMutationMock).toHaveBeenCalledWith({
      body: {
        pluginId: "demo",
        packageUrl: "https://example.com/demo.plugin.slab",
        packageSha256: SHA256,
        version: undefined,
      },
    });
  });
});

const SHA256 = "ab".repeat(32);
