import { useCallback, useEffect } from "preact/hooks";
import { QueryClientProvider } from "@tanstack/react-query";
import { getQueryClient } from "../utils/query_client.ts";
import { useLogout, useMe } from "../services/auth/hooks.ts";
import { useSites } from "../services/sites/hooks.ts";
import { getLastSite, pickSite, recoveryKey } from "../utils/site_storage.ts";
import { BottomNav, NavRail } from "../components/NavRail.tsx";
import type { ActivePage } from "../components/NavRail.tsx";

interface NavRailIslandProps {
  activePage: ActivePage;
  /** Site from URL (`/sites/[siteId]/...`). */
  siteId?: string;
}

function NavRailIslandInner({ activePage, siteId }: NavRailIslandProps) {
  const { data: user, isLoading } = useMe();
  const { data: sites } = useSites(!!user);
  const logout = useLogout();

  useEffect(() => {
    if (!isLoading && !user) {
      // Save unsaved editor work before redirecting
      import("../utils/workspace_signals.ts")
        .then(({ activePostId, editorBuffer, isDirty }) => {
          if (siteId && isDirty.value && activePostId.value) {
            localStorage.setItem(
              recoveryKey(siteId),
              JSON.stringify({
                postId: activePostId.value,
                buffer: editorBuffer.value,
              }),
            );
          }
        })
        .catch(() => {})
        .finally(() => {
          globalThis.location.href = "/auth/signin";
        });
    }
  }, [isLoading, user, siteId]);

  // URL site not owned (or gone) -> pick another
  useEffect(() => {
    if (siteId && sites && !sites.some((s) => s.id === siteId)) {
      globalThis.location.replace("/");
    }
  }, [siteId, sites]);

  const handleLogout = useCallback(() => {
    logout.mutate(undefined, {
      onSuccess: () => {
        globalThis.location.href = "/auth/signin";
      },
    });
  }, []);

  const ids = (sites ?? []).map((s) => s.id);
  const navProps = {
    user,
    isLoading,
    onLogout: handleLogout,
    isLoggingOut: logout.isPending,
    activePage,
    sites: sites ?? [],
    siteId: siteId ?? pickSite(ids, getLastSite()),
  };
  return (
    <>
      <NavRail {...navProps} />
      <BottomNav {...navProps} />
    </>
  );
}

export default function NavRailIsland(props: NavRailIslandProps) {
  return (
    <QueryClientProvider client={getQueryClient()}>
      <NavRailIslandInner {...props} />
    </QueryClientProvider>
  );
}
