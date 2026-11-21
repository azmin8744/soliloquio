import { useState } from "preact/hooks";
import { addTag } from "../utils/tags.ts";

interface TagInputProps {
  value: string[];
  onChange: (names: string[]) => void;
  suggestions: string[];
  listId: string;
}

export function TagInput({
  value,
  onChange,
  suggestions,
  listId,
}: TagInputProps) {
  const [draft, setDraft] = useState("");

  const commit = () => {
    onChange(addTag(value, draft));
    setDraft("");
  };

  const handleKeyDown = (e: KeyboardEvent) => {
    if (e.isComposing) return;
    if (e.key === "Enter" || e.key === ",") {
      e.preventDefault();
      commit();
    } else if (e.key === "Backspace" && !draft && value.length) {
      onChange(value.slice(0, -1));
    }
  };

  const remaining = suggestions.filter(
    (s) => !value.some((v) => v.toLowerCase() === s.toLowerCase()),
  );

  return (
    <div class="flex flex-wrap items-center gap-1 px-2 py-1.5 border border-gray-200 rounded focus-within:border-indigo-400">
      {value.map((name) => (
        <span
          key={name}
          class="inline-flex items-center gap-1 px-1.5 py-0.5 text-xs bg-indigo-50 text-indigo-700 rounded"
        >
          {name}
          <button
            type="button"
            aria-label={`Remove ${name}`}
            onClick={() => onChange(value.filter((v) => v !== name))}
            class="text-indigo-400 hover:text-indigo-700"
          >
            ✕
          </button>
        </span>
      ))}
      <input
        type="text"
        list={listId}
        value={draft}
        onInput={(e) => setDraft((e.target as HTMLInputElement).value)}
        onKeyDown={handleKeyDown}
        onBlur={commit}
        placeholder={value.length ? "" : "Add tags…"}
        class="flex-1 min-w-[6rem] text-sm outline-none text-gray-700"
      />
      <datalist id={listId}>
        {remaining.map((s) => (
          <option key={s} value={s} />
        ))}
      </datalist>
    </div>
  );
}
