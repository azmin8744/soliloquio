import { useCallback, useEffect } from "preact/hooks";
import { QueryClientProvider } from "@tanstack/react-query";
import { getQueryClient } from "../utils/query_client.ts";
import { useLogout, useMe } from "../services/auth/hooks.ts";
import { BottomNav, NavRail } from "../components/NavRail.tsx";

interface NavRailIslandProps {
  activePage: "posts" | "assets" | "settings";
}

function NavRailIslandInner({ activePage }: NavRailIslandProps) {
  const { data: user, isLoading } = useMe();
  const logout = useLogout();

  useEffect(() => {
    if (!isLoading && !user) {
      // Save unsaved editor work before redirecting
      import("../utils/workspace_signals.ts")
        .then(({ activePostId, editorBuffer, isDirty }) => {
          if (isDirty.value && activePostId.value) {
            localStorage.setItem(
              "soliloquio_editor_recovery",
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
  }, [isLoading, user]);

  const handleLogout = useCallback(() => {
    logout.mutate(undefined, {
      onSuccess: () => {
        globalThis.location.href = "/auth/signin";
      },
    });
  }, []);

  const navProps = {
    user,
    isLoading,
    onLogout: handleLogout,
    isLoggingOut: logout.isPending,
    activePage,
  };
  return (
    <>
      <NavRail {...navProps} />
      <BottomNav {...navProps} />
    </>
  );
}

export default function NavRailIsland({ activePage }: NavRailIslandProps) {
  return (
    <QueryClientProvider client={getQueryClient()}>
      <NavRailIslandInner activePage={activePage} />
    </QueryClientProvider>
  );
}
