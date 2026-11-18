import { useState } from "preact/hooks";
import { useCreateSite, useSites } from "../services/sites/hooks.ts";
import { SiteForm } from "./SiteForm.tsx";
import { Button } from "./Button.tsx";

/** Site list + create form (account settings). */
export default function SitesSection() {
  const { data: sites, isLoading } = useSites();
  const create = useCreateSite();
  const [showForm, setShowForm] = useState(false);

  return (
    <div class="space-y-4">
      <h3 class="text-lg font-medium text-gray-900">Sites</h3>
      {showForm ? (
        <SiteForm
          submitLabel="Create site"
          isPending={create.isPending}
          onSubmit={(input) => create.mutateAsync(input)}
          onSaved={(site) => {
            globalThis.location.href = `/sites/${site.id}/settings?created=1`;
          }}
        />
      ) : (
        <div class="flex justify-end">
          <Button type="button" onClick={() => setShowForm(true)}>
            New site
          </Button>
        </div>
      )}
      {isLoading ? (
        <p class="text-sm text-gray-500">Loading sites...</p>
      ) : (
        <ul class="divide-y divide-gray-200 border rounded-md">
          {sites?.map((s) => (
            <li key={s.id} class="flex items-center justify-between px-4 py-3">
              <div>
                <p class="text-sm font-medium text-gray-900">{s.name}</p>
                <p class="text-xs text-gray-500">{s.slug}</p>
              </div>
              <div class="flex gap-3 text-sm">
                <a class="text-indigo-600" href={`/sites/${s.id}/posts`}>
                  Posts
                </a>
                <a class="text-indigo-600" href={`/sites/${s.id}/settings`}>
                  Settings
                </a>
              </div>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
