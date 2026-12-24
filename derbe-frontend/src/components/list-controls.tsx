import { ChevronLeft, ChevronRight, Search } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";

export function ListSearch({
  value,
  onChange,
  label,
}: {
  value: string;
  onChange: (value: string) => void;
  label: string;
}) {
  return (
    <div className="relative mb-4 max-w-sm">
      <Search
        aria-hidden
        className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground"
      />
      <Input
        type="search"
        value={value}
        onChange={(event) => onChange(event.target.value)}
        placeholder={label}
        aria-label={label}
        className="pl-8"
      />
    </div>
  );
}

/** Previous and Next under a paged table. Hidden when everything fits on one page. */
export function PageControls({
  pageNumber,
  hasPrevious,
  nextCursor,
  isLoading,
  onPrevious,
  onNext,
}: {
  pageNumber: number;
  hasPrevious: boolean;
  nextCursor: number | null;
  /** The next page is loading: following a cursor now would skip or repeat rows. */
  isLoading: boolean;
  onPrevious: () => void;
  onNext: (cursor: number) => void;
}) {
  if (!hasPrevious && nextCursor === null) return null;
  return (
    <div className="flex items-center gap-2 border-t px-4 py-3">
      <span className="mr-auto text-sm text-muted-foreground">Page {pageNumber}</span>
      <Button
        variant="outline"
        size="sm"
        disabled={!hasPrevious || isLoading}
        onClick={onPrevious}
      >
        <ChevronLeft />
        Previous
      </Button>
      <Button
        variant="outline"
        size="sm"
        disabled={nextCursor === null || isLoading}
        onClick={() => nextCursor !== null && onNext(nextCursor)}
      >
        Next
        <ChevronRight />
      </Button>
    </div>
  );
}
