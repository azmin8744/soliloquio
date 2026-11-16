import { QueryClientProvider } from "@tanstack/react-query";
import { getQueryClient } from "../utils/query_client.ts";
import { useSite, useUpdateSite } from "../services/sites/hooks.ts";
import { SiteForm } from "../components/SiteForm.tsx";
import ApiKeysSection from "../components/ApiKeysSection.tsx";
import { setLastSite } from "../utils/site_storage.ts";
import { useEffect } from "preact/hooks";

interface Props {
  siteId: string;
}

function Inner({ siteId }: Props) {
  const { data: site, isLoading } = useSite(siteId);
  const update = useUpdateSite();

  useEffect(() => setLastSite(siteId), [siteId]);

  if (isLoading) return <p class="text-sm text-gray-500">Loading...</p>;
  if (!site) return <p class="text-sm text-gray-500">Site not found.</p>;

  return (
    <div class="space-y-10">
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
