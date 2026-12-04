import { beforeEach, describe, expect, it, vi } from 'vitest';
import { userEvent } from 'vitest/browser';
import { render } from 'vitest-browser-react';

import { getLocalAdminToken, setLocalAdminToken } from '@slab/api/admin-token';
import { setupToastMock } from '@slab/test-utils/mocks';

import { ClientAdminTokenCard } from '../client-admin-token-card';

vi.mock('sonner', () => setupToastMock());

vi.mock('@slab/i18n', () => ({
  useTranslation: () => ({
    t: (key: string) => key,
    i18n: { resolvedLanguage: 'en-US', language: 'en-US' },
  }),
}));

const STATUS = 'client-admin-token-status';
const SAVE = 'client-admin-token-save';
const CLEAR = 'client-admin-token-clear';
const INPUT_LABEL = 'pages.settings.clientToken.inputLabel';
const STATUS_NONE = 'pages.settings.clientToken.statusNone';
const STATUS_SAVED = 'pages.settings.clientToken.statusSaved';

describe('ClientAdminTokenCard', () => {
  beforeEach(() => {
    localStorage.clear();
    setLocalAdminToken(null);
  });

  it('reports that no token is saved, then saves the one entered', async () => {
    const onSaved = vi.fn<() => void>();
    const screen = await render(<ClientAdminTokenCard onSaved={onSaved} />);

    await expect.element(screen.getByTestId(STATUS)).toHaveTextContent(STATUS_NONE);
    await expect.element(screen.getByTestId(SAVE)).toBeDisabled();

    await userEvent.type(screen.getByLabelText(INPUT_LABEL), ' local-token ');
    await userEvent.click(screen.getByTestId(SAVE));

    expect(getLocalAdminToken()).toBe('local-token');
    expect(onSaved).toHaveBeenCalledOnce();
    await expect.element(screen.getByTestId(STATUS)).toHaveTextContent(STATUS_SAVED);
  });

  it('clears the saved token on request', async () => {
    setLocalAdminToken('local-token');
    const onSaved = vi.fn<() => void>();
    const screen = await render(<ClientAdminTokenCard onSaved={onSaved} />);

    await expect.element(screen.getByTestId(STATUS)).toHaveTextContent(STATUS_SAVED);
    await userEvent.click(screen.getByTestId(CLEAR));

    expect(getLocalAdminToken()).toBeNull();
    expect(onSaved).toHaveBeenCalledOnce();
    await expect.element(screen.getByTestId(STATUS)).toHaveTextContent(STATUS_NONE);
  });
});
