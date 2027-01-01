import { useCallback, useLayoutEffect, useRef } from "react";

/**
 * A function that never changes but always runs the latest version. Components that get it are not
 * drawn again only because their parent was. For event handlers, not for drawing.
 */
export function useStable<Args extends unknown[], Result>(
  handler: (...args: Args) => Result,
): (...args: Args) => Result {
  const latest = useRef(handler);
  useLayoutEffect(() => {
    latest.current = handler;
  });
  return useCallback((...args: Args) => latest.current(...args), []);
}
