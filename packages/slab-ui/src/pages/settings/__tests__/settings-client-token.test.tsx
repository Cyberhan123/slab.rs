import { beforeEach, describe, expect, it, vi } from 'vitest';
import { userEvent } from 'vitest/browser';
import { render } from 'vitest-browser-react';

import { setLocalAdminToken, getLocalAdminToken } from '@slab/api/admin-token';
import { setupSlabI18nMock } from '@slab/test-utils/mocks';

// A settings document that never loads: what a client without the admin token
// sees once the server requires one.
const refetch = vi.hoisted(() => vi.fn<() => Promise<unknown>>().mockResolvedValue(undefined));
const mutation = {
  mutateAsync: vi.fn<(arg: unknown) => Promise<unknown>>(),
};

vi.mock('@slab/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@slab/api')>()),
  default: {
    useQuery: () => ({
      data: undefined,
      error: new Error('401 Unauthorized'),
      isLoading: false,
      refetch,
    }),
    useMutation: () => mutation,
  },
}));

vi.mock('@slab/i18n', () => ({
  ...setupSlabI18nMock(),
  isAppLanguagePreference: () => false,
  applyAppLanguagePreference: vi.fn<() => unknown>(),
  translateServerField: () => '',
}));

vi.mock('react-router-dom', async (importOriginal) => ({
  ...(await importOriginal<typeof import('react-router-dom')>()),
  useBlocker: () => ({ state: 'unblocked', reset: () => {}, proceed: () => {} }),
}));

vi.mock('@slab/ui/hooks/use-header', () => ({ useHeader: () => {} }));
vi.mock('@slab/ui/store/ui-state-storage', () => ({
  useUiStatePersistenceStatus: () => null,
}));
vi.mock('../../plugins/components/plugin-permissions-card', () => ({
  PluginPermissionsCard: () => null,
}));

import SettingsPage from '../index';

describe('SettingsPage and the client admin token', () => {
  beforeEach(() => {
    localStorage.clear();
    setLocalAdminToken(null);
    refetch.mockClear();
  });

  it('lets the token be entered when the settings document cannot be loaded', async () => {
    const screen = await render(<SettingsPage />);

    await expect
      .element(screen.getByText('pages.settings.page.failedLoadTitle'))
      .toBeInTheDocument();

    await userEvent.type(
      screen.getByLabelText('pages.settings.clientToken.inputLabel'),
      'local-token',
    );
    await userEvent.click(screen.getByTestId('client-admin-token-save'));

    expect(getLocalAdminToken()).toBe('local-token');
    expect(refetch).toHaveBeenCalledOnce();
  });
});
