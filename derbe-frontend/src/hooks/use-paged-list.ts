import { useState } from "react";
import type { PageQuery } from "@/bindings/PageQuery";
import { useDebouncedValue } from "@/hooks/use-debounced-value";

/** How long after the last keystroke the search runs. */
const SEARCH_DELAY_MS = 300;

/**
 * The search box and page position of a paged list. The server gives each page's
 * `next_cursor`; the cursors already followed are kept, so Previous can go back.
 */
export function usePagedList() {
  const [search, setSearchText] = useState("");
  const [cursors, setCursors] = useState<number[]>([]);
  const debouncedSearch = useDebouncedValue(search.trim(), SEARCH_DELAY_MS);

  const pageQuery: PageQuery = {
    search: debouncedSearch || undefined,
    after: cursors.at(-1),
  };

  return {
    search,
    // A new search starts from the first page.
    setSearch: (text: string) => {
      setSearchText(text);
      setCursors([]);
    },
    pageQuery,
    pageNumber: cursors.length + 1,
    hasPrevious: cursors.length > 0,
    next: (cursor: number) => setCursors((current) => [...current, cursor]),
    previous: () => setCursors((current) => current.slice(0, -1)),
  };
}
