import { QueryClientProvider } from "@tanstack/react-query";
import { getQueryClient } from "../utils/query_client.ts";
import { useSite, useUpdateSite } from "../services/sites/hooks.ts";
import { SiteForm } from "../components/SiteForm.tsx";
import ApiKeysSection from "../components/ApiKeysSection.tsx";
import TagsSection from "../components/TagsSection.tsx";
import WebhooksSection from "../components/WebhooksSection.tsx";
import { setLastSite } from "../utils/site_storage.ts";
import { useEffect, useState } from "preact/hooks";

interface Props {
  siteId: string;
}

function Inner({ siteId }: Props) {
  const { data: site, isLoading } = useSite(siteId);
  const update = useUpdateSite();

  const [created, setCreated] = useState(false);

  useEffect(() => setLastSite(siteId), [siteId]);

  // one-shot flash from create; strip param so reload won't repeat
  useEffect(() => {
    const url = new URL(globalThis.location.href);
    if (url.searchParams.get("created") !== "1") return;
    setCreated(true);
    url.searchParams.delete("created");
    history.replaceState(null, "", url);
  }, []);

  if (isLoading) return <p class="text-sm text-gray-500">Loading...</p>;
  if (!site) return <p class="text-sm text-gray-500">Site not found.</p>;

  return (
    <div class="space-y-10">
      {created && (
        <div
          role="status"
          class="flex items-start justify-between gap-3 rounded-md border border-green-200 bg-green-50 px-4 py-3 text-sm text-green-800"
        >
          <p>"{site.name}" was created successfully.</p>
          <button
            type="button"
            aria-label="Dismiss"
            class="text-green-700 hover:text-green-900"
            onClick={() => setCreated(false)}
          >
            ×
          </button>
        </div>
      )}
      <div class="space-y-4">
        <h3 class="text-lg font-medium text-gray-900">Site settings</h3>
        <SiteForm
          site={site}
          submitLabel="Save"
          isPending={update.isPending}
          onSubmit={(input) => update.mutateAsync({ id: siteId, ...input })}
        />
      </div>
      <hr class="border-gray-200" />
      <ApiKeysSection siteId={siteId} />
      <hr class="border-gray-200" />
      <TagsSection siteId={siteId} />
      <hr class="border-gray-200" />
      <WebhooksSection siteId={siteId} />
    </div>
  );
}

export default function SiteSettingsForm({ siteId }: Props) {
  return (
    <QueryClientProvider client={getQueryClient()}>
      <Inner siteId={siteId} />
    </QueryClientProvider>
  );
}
