import { cn } from "cn";
import avatar from "../assistant-avatar.png";

const SIZES = {
  compact: { badge: "size-8", image: "size-6" },
  trigger: { badge: "size-14", image: "size-12" },
} as const;

export function AssistantAvatar({ size }: { size: keyof typeof SIZES }) {
  return (
    <span
      aria-hidden="true"
      className={cn(
        "inline-flex shrink-0 items-center justify-center rounded-full border border-stone-300 bg-white shadow-sm",
        SIZES[size].badge,
      )}
    >
      <img alt="" src={avatar} className={cn("object-contain", SIZES[size].image)} />
    </span>
  );
}
