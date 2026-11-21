import { useState } from "preact/hooks";
import { useDeleteTag, useRenameTag, useTags } from "../services/tags/hooks.ts";
import type { Tag } from "../domains/tags.ts";
import { filterTags, paginate } from "../utils/tags.ts";

const PAGE_SIZE = 10;

interface TagsSectionProps {
  siteId: string;
}

function TagRow({ tag }: { tag: Tag }) {
  const rename = useRenameTag();
  const remove = useDeleteTag();
  const [editing, setEditing] = useState(false);
  const [name, setName] = useState(tag.name);
  const [error, setError] = useState<string | null>(null);

  const save = (e: Event) => {
    e.preventDefault();
    if (!name.trim() || name.trim() === tag.name) return setEditing(false);
    rename.mutate(
      { id: tag.id, name },
      {
        onSuccess: (data) => {
          if (data.__typename === "Tag") {
            setEditing(false);
            setError(null);
          } else if ("message" in data) {
            setError(data.message);
          }
        },
      },
    );
  };

  const handleDelete = () => {
    if (confirm(`Delete tag "${tag.name}"? It will be removed from all posts.`))
      remove.mutate(tag.id);
  };

  return (
    <li class="px-4 py-3">
      {editing ? (
        <form onSubmit={save} class="flex gap-2">
          <input
            class="flex-1 rounded-md border-gray-300 border px-2 py-1 text-sm"
            value={name}
            onInput={(e) => setName(e.currentTarget.value)}
            autoFocus
          />
          <button type="submit" class="text-sm text-indigo-600">
            Save
          </button>
          <button
            type="button"
            class="text-sm text-gray-500"
            onClick={() => {
              setEditing(false);
              setName(tag.name);
              setError(null);
            }}
          >
            Cancel
          </button>
        </form>
      ) : (
        <div class="flex items-center justify-between">
          <div>
            <p class="text-sm font-medium text-gray-900">{tag.name}</p>
            <p class="text-xs text-gray-500 font-mono">{tag.slug}</p>
          </div>
          <div class="flex gap-3">
            <button
              type="button"
              class="text-sm text-gray-600 hover:text-gray-900"
              onClick={() => setEditing(true)}
            >
              Rename
            </button>
            <button
              type="button"
              class="text-sm text-red-600 hover:text-red-800 disabled:opacity-50"
              onClick={handleDelete}
              disabled={remove.isPending}
            >
              Delete
            </button>
          </div>
        </div>
      )}
      {error && <p class="mt-1 text-xs text-red-600">{error}</p>}
    </li>
  );
}

export default function TagsSection({ siteId }: TagsSectionProps) {
  const { data: tags, isLoading } = useTags(siteId);
  const [page, setPage] = useState(1);
  const [query, setQuery] = useState("");
  const matched = filterTags(tags ?? [], query);
  const view = paginate(matched, page, PAGE_SIZE);
  const btn =
    "px-3 py-1 text-sm rounded-md border border-gray-300 text-gray-700 hover:bg-gray-50 disabled:opacity-40 disabled:hover:bg-transparent";

  return (
    <div class="space-y-4">
      <h3 class="text-lg font-medium text-gray-900">Tags</h3>
      <p class="text-sm text-gray-500">
        Tags are created from the post editor. Renaming also changes the slug.
      </p>
      {!!tags?.length && (
        <input
          type="search"
          class="w-full rounded-md border-gray-300 border px-3 py-2 text-sm shadow-sm"
          placeholder="Filter by name"
          value={query}
          onInput={(e) => {
            setQuery(e.currentTarget.value);
            setPage(1);
          }}
        />
      )}
      {isLoading ? (
        <p class="text-sm text-gray-500">Loading tags...</p>
      ) : (
        <ul class="divide-y divide-gray-200 border rounded-md">
          {tags && tags.length === 0 && (
            <li class="px-4 py-3 text-sm text-gray-400">No tags yet.</li>
          )}
          {!!tags?.length && matched.length === 0 && (
            <li class="px-4 py-3 text-sm text-gray-400">No matching tags.</li>
          )}
          {view.items.map((tag) => (
            <TagRow key={tag.id} tag={tag} />
          ))}
        </ul>
      )}
      {view.totalPages > 1 && (
        <nav class="flex items-center justify-between">
          <button
            type="button"
            class={btn}
            disabled={view.page === 1}
            onClick={() => setPage(view.page - 1)}
          >
            ← Previous
          </button>
          <span class="text-sm text-gray-500">
            Page {view.page} of {view.totalPages} · {matched.length} tags
          </span>
          <button
            type="button"
            class={btn}
            disabled={view.page === view.totalPages}
            onClick={() => setPage(view.page + 1)}
          >
            Next →
          </button>
        </nav>
      )}
    </div>
  );
}
