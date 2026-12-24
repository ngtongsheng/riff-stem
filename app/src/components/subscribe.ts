// Backend events for the life of an effect.

import type { UnlistenFn } from "@tauri-apps/api/event";

/** Starts `watch` and returns what an effect does to end it. `onEvent` is not called after that. */
export function subscribe<T>(
  watch: (onEvent: (event: T) => void) => Promise<UnlistenFn>,
  onEvent: (event: T) => void,
  onFail: (reason: unknown) => void,
) {
  let gone = false;
  const watching = watch((event) => {
    if (!gone) onEvent(event);
  });
  watching.catch(onFail);
  return () => {
    gone = true;
    watching.then(
      (unlisten) => unlisten(),
      // Told to `onFail`.
      () => {},
    );
  };
}
