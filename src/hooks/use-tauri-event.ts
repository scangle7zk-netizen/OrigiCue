import * as React from "react";
import { listenEvent } from "@/lib/ipc";
import type { IpcEventMap, IpcEventName } from "@/types";

/**
 * Subscribes to a typed Tauri event and cleans up automatically on unmount.
 */
export function useTauriEvent<E extends IpcEventName>(
  eventName: E,
  handler: (payload: IpcEventMap[E]) => void,
  enabled = true
): void {
  const handlerRef = React.useRef(handler);
  handlerRef.current = handler;

  React.useEffect(() => {
    if (!enabled) return;
    let active = true;
    let unlisten: (() => void) | null = null;

    void listenEvent(eventName, (payload) => {
      if (active) {
        handlerRef.current(payload);
      }
    }).then((fn) => {
      if (active) {
        unlisten = fn;
      } else {
        fn();
      }
    });

    return () => {
      active = false;
      if (unlisten) {
        unlisten();
      }
    };
  }, [eventName, enabled]);
}
