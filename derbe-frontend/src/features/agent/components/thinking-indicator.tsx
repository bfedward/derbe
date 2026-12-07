import { useEffect, useState } from "react";
import { Marker, MarkerContent, MarkerIcon } from "@/components/ui/marker";
import { Spinner } from "@/components/ui/spinner";

const TICK_MS = 1000;

/** Mounted only while a reply is pending, so the timer is the length of the wait. */
export function ThinkingIndicator() {
  const [seconds, setSeconds] = useState(0);

  useEffect(() => {
    const timer = setInterval(() => setSeconds((current) => current + 1), TICK_MS);
    return () => clearInterval(timer);
  }, []);

  return (
    <Marker role="status">
      <MarkerIcon>
        <Spinner />
      </MarkerIcon>
      <MarkerContent className="flex items-baseline gap-1">
        <span className="animate-pulse">Thinking...</span>
        <span className="tabular-nums">({seconds}s)</span>
      </MarkerContent>
    </Marker>
  );
}
