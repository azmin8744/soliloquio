import { useEffect } from "preact/hooks";
import { QueryClientProvider } from "@tanstack/react-query";
import { getQueryClient } from "../utils/query_client.ts";
import { useMe } from "../services/auth/hooks.ts";
import { useSites } from "../services/sites/hooks.ts";
import { getLastSite, pickSite } from "../utils/site_storage.ts";

/** `/` -> last used site's posts, else first site. */
function Inner() {
  const { data: user, isLoading } = useMe();
  const { data: sites } = useSites(!!user);

  useEffect(() => {
    if (!isLoading && !user) globalThis.location.replace("/auth/signin");
  }, [isLoading, user]);

  useEffect(() => {
    if (!sites) return;
    const id = pickSite(
      sites.map((s) => s.id),
      getLastSite(),
    );
    globalThis.location.replace(id ? `/sites/${id}/posts` : "/settings");
  }, [sites]);

  return <p class="p-8 text-sm text-gray-500">Loading...</p>;
}

export default function SiteRedirect() {
  return (
    <QueryClientProvider client={getQueryClient()}>
      <Inner />
    </QueryClientProvider>
  );
}
