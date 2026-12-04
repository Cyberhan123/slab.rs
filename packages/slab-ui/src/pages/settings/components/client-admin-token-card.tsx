import { useState } from 'react';
import { KeyRound } from 'lucide-react';
import { toast } from 'sonner';

import { getLocalAdminToken, setLocalAdminToken } from '@slab/api/admin-token';
import { Button } from '@slab/components/button';
import { Input } from '@slab/components/input';
import { useTranslation } from '@slab/i18n';

/**
 * The admin token this device presents to slab-server, kept apart from the
 * settings document on purpose: when the server requires a token this device
 * does not have, the document itself is out of reach, and this card is the way
 * back in. Saving `server.admin.token` in the settings above records the same
 * value here.
 */
export function ClientAdminTokenCard({ onSaved }: { onSaved?: () => void }) {
  const { t } = useTranslation();
  const [draft, setDraft] = useState('');
  const [saved, setSaved] = useState(getLocalAdminToken);

  function save() {
    setLocalAdminToken(draft);
    setSaved(getLocalAdminToken());
    setDraft('');
    toast.success(t('pages.settings.clientToken.saveToast'));
    onSaved?.();
  }

  function clear() {
    setLocalAdminToken(null);
    setSaved(null);
    toast.success(t('pages.settings.clientToken.clearToast'));
    onSaved?.();
  }

  return (
    <section
      className="scroll-mt-8 rounded-[20px] border border-border/40 bg-[color:color-mix(in_oklab,var(--secondary)_70%,transparent)] p-6 md:p-8"
      data-testid="client-admin-token-card"
    >
      <div className="space-y-2">
        <div className="flex items-center gap-2">
          <KeyRound className="size-5 text-primary" />
          <h2 className="text-lg font-bold tracking-tight text-foreground">
            {t('pages.settings.clientToken.title')}
          </h2>
        </div>
        <p className="text-sm leading-7 text-muted-foreground">
          {t('pages.settings.clientToken.description')}
        </p>
      </div>

      <p
        className="mt-4 text-sm text-muted-foreground"
        data-testid="client-admin-token-status"
      >
        {saved
          ? t('pages.settings.clientToken.statusSaved')
          : t('pages.settings.clientToken.statusNone')}
      </p>

      <div className="mt-3 flex flex-wrap items-center gap-2">
        <Input
          type="password"
          value={draft}
          onChange={(event) => setDraft(event.target.value)}
          aria-label={t('pages.settings.clientToken.inputLabel')}
          autoComplete="off"
          spellCheck={false}
          className="max-w-sm font-mono"
        />
        <Button
          size="sm"
          disabled={draft.trim().length === 0}
          onClick={save}
          data-testid="client-admin-token-save"
        >
          {t('pages.settings.clientToken.save')}
        </Button>
        {saved ? (
          <Button variant="quiet" size="sm" onClick={clear} data-testid="client-admin-token-clear">
            {t('pages.settings.clientToken.clear')}
          </Button>
        ) : null}
      </div>
    </section>
  );
}
