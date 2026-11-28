import { useEffect, useState } from "react";
import { useLocation, useNavigate } from "react-router-dom";

/**
 * Reads a one-off `message` passed with navigate(..., { state: { message } }),
 * then removes it from the history entry so it doesn't reappear on refresh or
 * when navigating back. Other state (such as the login page's `from`) is kept.
 */
export function useFlashMessage(): string | undefined {
  const location = useLocation();
  const navigate = useNavigate();
  const [message] = useState(
    () => (location.state as { message?: string } | null)?.message,
  );

  useEffect(() => {
    const state = location.state as { message?: string } | null;
    if (!state?.message) return;
    const { message: _message, ...rest } = state;
    navigate(
      { pathname: location.pathname, search: location.search },
      { replace: true, state: Object.keys(rest).length > 0 ? rest : null },
    );
  }, [location, navigate]);

  return message;
}
