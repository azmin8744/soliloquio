import { useEffect, useState } from "preact/hooks";
import type { Site } from "../domains/sites.ts";
import type { SiteInput, SiteMutationResult } from "../services/sites/types.ts";
import { Button } from "./Button.tsx";
import { Input } from "./Input.tsx";

interface SiteFormProps {
  site?: Site;
  submitLabel: string;
  isPending: boolean;
  onSubmit: (input: SiteInput) => Promise<SiteMutationResult>;
  onSaved?: (site: Site) => void;
}

const empty = {
  name: "",
  slug: "",
  siteTitle: "",
  displayName: "",
  bio: "",
};

/** Create / edit site metadata. Blank optional fields are cleared. */
export function SiteForm({
  site,
  submitLabel,
  isPending,
  onSubmit,
  onSaved,
}: SiteFormProps) {
  const [form, setForm] = useState(empty);
  const [message, setMessage] = useState<{
    text: string;
    ok: boolean;
  } | null>(null);

  useEffect(() => {
    if (site) {
      setForm({
        name: site.name,
        slug: site.slug,
        siteTitle: site.siteTitle ?? "",
        displayName: site.displayName ?? "",
        bio: site.bio ?? "",
      });
    }
  }, [site]);

  const set =
    (k: keyof typeof empty) => (e: { currentTarget: { value: string } }) =>
      setForm({ ...form, [k]: e.currentTarget.value });

  const handleSubmit = async (e: Event) => {
    e.preventDefault();
    setMessage(null);
    try {
      const data = await onSubmit(form);
      if (data.__typename === "Site") {
        setMessage({ text: "Saved", ok: true });
        onSaved?.(data);
      } else {
        setMessage({ text: data.message, ok: false });
      }
    } catch (err) {
      setMessage({ text: (err as Error).message, ok: false });
    }
  };

  return (
    <form onSubmit={handleSubmit} class="space-y-4">
      <Input
        id="site-name"
        label="Name (admin)"
        value={form.name}
        onInput={set("name")}
        required
      />
      <Input
        id="site-slug"
        label="Slug"
        value={form.slug}
        onInput={set("slug")}
        pattern="[a-z0-9\-]{1,64}"
        title="a-z, 0-9, - (max 64)"
        required
      />
      <Input
        id="site-title"
        label="Site title (public)"
        value={form.siteTitle}
        onInput={set("siteTitle")}
      />
      <Input
        id="site-display-name"
        label="Author display name (public)"
        value={form.displayName}
        onInput={set("displayName")}
      />
      <div class="space-y-1">
        <label for="site-bio" class="block text-sm font-medium text-gray-700">
          Author bio (public)
        </label>
        <textarea
          id="site-bio"
          class="block w-full rounded-md border border-gray-300 px-3 py-2 shadow-sm sm:text-sm"
          rows={3}
          value={form.bio}
          onInput={set("bio")}
        />
      </div>
      {message && (
        <p
          class={`text-sm ${message.ok ? "text-green-700" : "text-red-700"}`}
          role="status"
        >
          {message.text}
        </p>
      )}
      <div class="flex justify-end">
        <Button type="submit" isLoading={isPending}>
          {submitLabel}
        </Button>
      </div>
    </form>
  );
}
