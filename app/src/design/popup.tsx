// A small window above the button that opened it; the rest of the app stays usable. Mount it to open it, inside the
// positioned box that holds its button: it stands above that box, 16 in from its right edge. Escape and a press outside
// close it.

import { Stack } from "@ngtongsheng/design-system";
import { type ReactNode, useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from "react";
import "./base.css";
import "./popup.css";

interface PopupProps {
  /** Read out, not shown. */
  title: string;
  onClose: () => void;
  children: ReactNode;
}

export function Popup({ title, onClose, children }: PopupProps) {
  const popup = useRef<HTMLDialogElement>(null);
  // Read while rendering, before the popup takes the keyboard. Chromium focuses a button that is pressed.
  const [opener] = useState(() => document.activeElement);

  useLayoutEffect(() => {
    const element = popup.current;
    element?.focus({ preventScroll: true });
    return () => {
      const active = document.activeElement;
      // Unless something else was pressed and has the keyboard now.
      const held = active === document.body || element?.contains(active);
      if (held && opener instanceof HTMLElement) opener.focus({ preventScroll: true });
    };
  }, [opener]);

  const close = useEffectEvent(() => onClose());
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !event.defaultPrevented) close();
    };
    const onPointerDown = ({ target }: PointerEvent) => {
      if (!(target instanceof Node) || popup.current?.contains(target)) return;
      // A press on the opener is its own business: it would open the popup again.
      if (opener !== document.body && opener?.contains(target)) return;
      close();
    };
    document.addEventListener("keydown", onKeyDown);
    document.addEventListener("pointerdown", onPointerDown, true);
    return () => {
      document.removeEventListener("keydown", onKeyDown);
      document.removeEventListener("pointerdown", onPointerDown, true);
    };
  }, [opener]);

  return (
    <dialog open ref={popup} className="ui-popup" aria-label={title} tabIndex={-1}>
      <Stack gap={16}>{children}</Stack>
    </dialog>
  );
}
