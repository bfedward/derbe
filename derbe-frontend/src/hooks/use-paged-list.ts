import { useState } from "react";
import { useDebouncedValue } from "@/hooks/use-debounced-value";

/** How long after the last keystroke the search runs. */
const SEARCH_DELAY_MS = 300;

/**
 * The search box and page position of a paged list. The server gives each page's
 * `next_cursor`; the cursors already followed are kept, so Previous can go back.
 */
export function usePagedList<C = number>() {
  const [search, setSearchText] = useState("");
  const [cursors, setCursors] = useState<C[]>([]);
  const debouncedSearch = useDebouncedValue(search.trim(), SEARCH_DELAY_MS);
  const restart = () => setCursors([]);

  return {
    search,
    // A new search starts from the first page.
    setSearch: (text: string) => {
      setSearchText(text);
      restart();
    },
    /** The search to send, once typing has paused. */
    searchTerm: debouncedSearch || undefined,
    after: cursors.at(-1),
    pageNumber: cursors.length + 1,
    hasPrevious: cursors.length > 0,
    next: (cursor: C) => setCursors((current) => [...current, cursor]),
    previous: () => setCursors((current) => current.slice(0, -1)),
    /** Back to page 1, for when the filters change. */
    restart,
  };
}
