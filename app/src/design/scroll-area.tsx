// The part of a card that takes the room left over and scrolls when its content does not fit.

import type { ReactNode } from "react";
import "./base.css";
import "./scroll-area.css";

interface ScrollAreaProps {
  /** The space between its children. */
  gap: "tight" | "wide";
  children: ReactNode;
}

export function ScrollArea({ gap, children }: ScrollAreaProps) {
  return <div className={`ui-scroll-area ui-scroll-area-${gap}`}>{children}</div>;
}
