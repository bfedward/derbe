import { cn } from "cn";
import { type CSSProperties, type ReactNode, useEffect, useRef, useState } from "react";
import type { CurrentUser } from "@/bindings/CurrentUser";
import { useDockWidth } from "../use-dock-width";
import { useLeaveAssistant } from "../use-leave-assistant";
import { AssistantAvatar } from "./assistant-avatar";
import { AssistantPanel } from "./assistant-panel";

// Tailwind's `lg`: from here the panel sits beside the page instead of covering it.
const DOCKED_QUERY = "(min-width: 64rem)";

interface AssistantDockProps {
  user: CurrentUser;
  children: ReactNode;
}

/** Floating launcher plus a side panel that pushes the page over on wide screens. */
export function AssistantDock({ user, children }: AssistantDockProps) {
  const [isOpen, setIsOpen] = useState(false);
  // State lives here, not in the panel, so closing it keeps the conversation.
  const assistant = useLeaveAssistant(user.unid);
  const dock = useDockWidth();
  const triggerRef = useRef<HTMLButtonElement>(null);
  const wasOpen = useRef(false);
  const style = { "--assistant-width": `${dock.width}px` } as CSSProperties;
  // Demo accounts cannot create leave, so they get no assistant.
  const isAvailable = user.role !== "Demo";

  useEffect(() => {
    if (!isOpen) return;
    function closeOnEscape(event: KeyboardEvent) {
      // Menus and dialogs that handle Escape themselves mark it as handled.
      if (event.key === "Escape" && !event.defaultPrevented) setIsOpen(false);
    }
    window.addEventListener("keydown", closeOnEscape);
    return () => window.removeEventListener("keydown", closeOnEscape);
  }, [isOpen]);

  useEffect(() => {
    if (wasOpen.current && !isOpen) triggerRef.current?.focus();
    wasOpen.current = isOpen;
  }, [isOpen]);

  // Following a link should show the page, which a full screen panel would hide.
  function handleNavigate() {
    if (!window.matchMedia(DOCKED_QUERY).matches) setIsOpen(false);
  }

  return (
    <>
      <div
        className={cn(
          "min-w-0 transition-[margin] duration-200 motion-reduce:transition-none",
          isOpen && "lg:mr-(--assistant-width)",
        )}
        style={style}
      >
        {children}
      </div>
      {isOpen && (
        <AssistantPanel
          // Only shapes the suggestions: the server decides what each user may do.
          canDecide={user.role === "Admin" || user.role === "Manager"}
          assistant={assistant}
          dock={dock}
          style={style}
          onClose={() => setIsOpen(false)}
          onNavigate={handleNavigate}
        />
      )}
      {isAvailable && !isOpen && (
        <button
          ref={triggerRef}
          type="button"
          aria-label="Open assistant"
          title="Ask Derbe Assistant"
          className="fixed right-6 bottom-6 z-50 rounded-full shadow-lg transition-transform hover:scale-105 focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:outline-none"
          onClick={() => setIsOpen(true)}
        >
          <AssistantAvatar size="trigger" />
        </button>
      )}
    </>
  );
}
