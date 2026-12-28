import { useId } from "react";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

export interface DateRange {
  /** `YYYY-MM-DD`, or "" when not set. */
  from: string;
  to: string;
}

export const NO_DATES: DateRange = { from: "", to: "" };

/** Two optional dates. Each limits the other, so the range can't end before it starts. */
export function DateRangeFilter({
  value,
  onChange,
}: {
  value: DateRange;
  onChange: (value: DateRange) => void;
}) {
  const fromId = useId();
  const toId = useId();
  return (
    <div className="flex flex-wrap items-center gap-2">
      <Label htmlFor={fromId} className="text-sm text-muted-foreground">
        From
      </Label>
      <Input
        id={fromId}
        type="date"
        className="w-40"
        value={value.from}
        max={value.to || undefined}
        onChange={(event) => onChange({ ...value, from: event.target.value })}
      />
      <Label htmlFor={toId} className="text-sm text-muted-foreground">
        To
      </Label>
      <Input
        id={toId}
        type="date"
        className="w-40"
        value={value.to}
        min={value.from || undefined}
        onChange={(event) => onChange({ ...value, to: event.target.value })}
      />
    </div>
  );
}
