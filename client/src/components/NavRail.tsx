import type { ComponentChildren } from "preact";
import type { User } from "../domains/users.ts";
import type { Site } from "../domains/sites.ts";

// --- Atom: style utility ---

function NavRailPanel(active?: boolean): string {
  return active
    ? "p-2 rounded-lg bg-gray-700 text-white"
    : "p-2 rounded-lg text-gray-400 hover:text-white hover:bg-gray-800 transition-colors";
}

// --- Molecules ---

interface NavRailLinkProps {
  href: string;
  active?: boolean;
  title?: string;
  children: ComponentChildren;
}

export function NavRailLink({
  href,
  active,
  title,
  children,
}: NavRailLinkProps) {
  if (active) {
    return (
      <span class={NavRailPanel(true)} title={title}>
        {children}
      </span>
    );
  }
  return (
    <a href={href} class={NavRailPanel()} title={title}>
      {children}
    </a>
  );
}

interface NavRailButtonProps {
  onClick: () => void;
  disabled?: boolean;
  title?: string;
  children: ComponentChildren;
}

export function NavRailButton({
  onClick,
  disabled,
  title,
  children,
}: NavRailButtonProps) {
  return (
    <button
      type="button"
      class={NavRailPanel()}
      onClick={onClick}
      disabled={disabled}
      title={title}
    >
      {children}
    </button>
  );
}

// --- NavRail ---

const PostsIcon = () => (
  <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
    <path
      stroke-linecap="round"
      stroke-linejoin="round"
      stroke-width="2"
      d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z"
    />
  </svg>
);

const AssetsIcon = () => (
  <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
    <path
      stroke-linecap="round"
      stroke-linejoin="round"
      stroke-width="2"
      d="M4 16l4.586-4.586a2 2 0 012.828 0L16 16m-2-2l1.586-1.586a2 2 0 012.828 0L20 14m-6-6h.01M6 20h12a2 2 0 002-2V6a2 2 0 00-2-2H6a2 2 0 00-2 2v12a2 2 0 002 2z"
    />
  </svg>
);

const GearIcon = () => (
  <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
    <path
      stroke-linecap="round"
      stroke-linejoin="round"
      stroke-width="2"
      d="M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z"
    />
    <path
      stroke-linecap="round"
      stroke-linejoin="round"
      stroke-width="2"
      d="M15 12a3 3 0 11-6 0 3 3 0 016 0z"
    />
  </svg>
);

const LogoutIcon = () => (
  <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
    <path
      stroke-linecap="round"
      stroke-linejoin="round"
      stroke-width="2"
      d="M17 16l4-4m0 0l-4-4m4 4H7m6 4v1a3 3 0 01-3 3H6a3 3 0 01-3-3V7a3 3 0 013-3h4a3 3 0 013 3v1"
    />
  </svg>
);

const GlobeIcon = () => (
  <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
    <path
      stroke-linecap="round"
      stroke-linejoin="round"
      stroke-width="2"
      d="M21 12a9 9 0 01-9 9m9-9a9 9 0 00-9-9m9 9H3m9 9a9 9 0 01-9-9m9 9c1.657 0 3-4.03 3-9s-1.343-9-3-9m0 18c-1.657 0-3-4.03-3-9s1.343-9 3-9m-9 9a9 9 0 019-9"
    />
  </svg>
);

export type ActivePage = "posts" | "siteSettings" | "assets" | "settings";

interface NavRailProps {
  user: User | null | undefined;
  isLoading: boolean;
  onLogout: () => void;
  isLoggingOut: boolean;
  activePage: ActivePage;
  sites: Site[];
  /** Current site (URL) or fallback (last used / first). */
  siteId: string | null;
}

const sitePath = (siteId: string | null, page: "posts" | "settings") =>
  siteId ? `/sites/${siteId}/${page}` : "/";

interface SiteSwitcherProps {
  sites: Site[];
  siteId: string | null;
  activePage: ActivePage;
  /** Menu side: right of rail (desktop) or above bottom nav (mobile). */
  placement?: "right" | "top";
  class?: string;
}

const menuPos = {
  right: "left-full top-0 pl-2",
  top: "bottom-full left-0 pb-2",
};

/** Initial badge; hover/focus opens site menu. */
export function SiteSwitcher({
  sites,
  siteId,
  activePage,
  placement = "right",
  class: cls = "",
}: SiteSwitcherProps) {
  const current = sites.find((s) => s.id === siteId);
  if (!current) return null;
  const page = activePage === "siteSettings" ? "settings" : "posts";
  const others = sites.filter((s) => s.id !== current.id);
  return (
    <div class={`relative group ${cls}`}>
      <button
        type="button"
        aria-label={`Site: ${current.name}`}
        aria-haspopup="menu"
        class="w-9 h-9 rounded-lg bg-gray-700 text-white text-sm font-semibold flex items-center justify-center group-hover:bg-gray-600 transition-colors"
      >
        {current.name[0]?.toUpperCase() ?? "?"}
      </button>
      {/* pad bridges gap so hover survives pointer travel */}
      <div
        class={`absolute z-50 ${menuPos[placement]} invisible opacity-0 group-hover:visible group-hover:opacity-100 group-focus-within:visible group-focus-within:opacity-100 transition-opacity`}
      >
        <div
          role="menu"
          class="w-56 rounded-xl bg-gray-800 border border-gray-700 shadow-lg p-2 text-sm"
        >
          <div class="px-3 py-2">
            <p class="text-[10px] uppercase tracking-wide text-gray-500">
              Current site
            </p>
            <p class="text-white font-medium truncate">{current.name}</p>
          </div>
          {others.length > 0 && (
            <>
              <div class="my-2 border-t border-gray-700" />
              <ul>
                {others.map((s) => (
                  <li key={s.id}>
                    <a
                      role="menuitem"
                      href={sitePath(s.id, page)}
                      class="block px-3 py-2 rounded-lg text-gray-300 hover:text-white hover:bg-gray-700 truncate transition-colors"
                    >
                      {s.name}
                    </a>
                  </li>
                ))}
              </ul>
            </>
          )}
        </div>
      </div>
    </div>
  );
}

export function NavRail({
  user,
  isLoading,
  onLogout,
  isLoggingOut,
  activePage,
  sites,
  siteId,
}: NavRailProps) {
  return (
    <div class="w-16 bg-gray-900 hidden md:flex flex-col items-center py-4 flex-shrink-0">
      <div class="flex flex-col items-center gap-1">
        <div class="text-white font-bold text-lg mb-2" title="Soliloquio">
          S
        </div>
        <SiteSwitcher
          sites={sites}
          siteId={siteId}
          activePage={activePage}
          class="mb-2"
        />
        <NavRailLink
          href={sitePath(siteId, "posts")}
          active={activePage === "posts"}
          title="Posts"
        >
          <PostsIcon />
        </NavRailLink>
        <NavRailLink
          href={sitePath(siteId, "settings")}
          active={activePage === "siteSettings"}
          title="Site settings"
        >
          <GlobeIcon />
        </NavRailLink>
        <NavRailLink
          href="/assets"
          active={activePage === "assets"}
          title="Assets"
        >
          <AssetsIcon />
        </NavRailLink>
      </div>

      <div class="flex flex-col items-center gap-1 mt-auto">
        {isLoading ? (
          <div class="w-8 h-8 bg-gray-700 rounded-full animate-pulse" />
        ) : user ? (
          <>
            <NavRailLink
              href="/settings"
              active={activePage === "settings"}
              title="Settings"
            >
              <GearIcon />
            </NavRailLink>
            <div
              class="w-8 h-8 bg-indigo-500 rounded-full flex items-center justify-center text-white text-xs font-medium my-1"
              title={user.email}
            >
              {user.email[0].toUpperCase()}
            </div>
            <NavRailButton
              onClick={onLogout}
              disabled={isLoggingOut}
              title="Sign out"
            >
              <LogoutIcon />
            </NavRailButton>
          </>
        ) : null}
      </div>
    </div>
  );
}

export function BottomNav({
  user,
  isLoading,
  onLogout,
  isLoggingOut,
  activePage,
  sites,
  siteId,
}: NavRailProps) {
  if (!isLoading && !user) return null;

  const item = (active: boolean) =>
    `flex flex-col items-center gap-0.5 px-3 py-1 transition-colors ${
      active ? "text-white" : "text-gray-400 hover:text-gray-200"
    }`;

  return (
    <nav class="md:hidden fixed bottom-0 inset-x-0 h-14 bg-gray-900 flex items-center justify-around z-50 border-t border-gray-800">
      <SiteSwitcher
        sites={sites}
        siteId={siteId}
        activePage={activePage}
        placement="top"
      />
      <a href={sitePath(siteId, "posts")} class={item(activePage === "posts")}>
        <PostsIcon />
        <span class="text-[10px]">Posts</span>
      </a>
      <a
        href={sitePath(siteId, "settings")}
        class={item(activePage === "siteSettings")}
      >
        <GlobeIcon />
        <span class="text-[10px]">Site</span>
      </a>
      <a href="/assets" class={item(activePage === "assets")}>
        <AssetsIcon />
        <span class="text-[10px]">Assets</span>
      </a>
      {isLoading ? (
        <div class="w-8 h-8 bg-gray-700 rounded-full animate-pulse" />
      ) : (
        user && (
          <>
            <a href="/settings" class={item(activePage === "settings")}>
              <GearIcon />
              <span class="text-[10px]">Settings</span>
            </a>
            <button
              type="button"
              onClick={onLogout}
              disabled={isLoggingOut}
              class={item(false)}
            >
              <LogoutIcon />
              <span class="text-[10px]">Logout</span>
            </button>
          </>
        )
      )}
    </nav>
  );
}
