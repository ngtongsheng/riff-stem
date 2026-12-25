// The part of a card that takes the room left over and scrolls when its content does not fit.

import { Stack } from "@ngtongsheng/design-system";
import type { ReactNode } from "react";
import "./base.css";
import "./scroll-area.css";

interface ScrollAreaProps {
  children: ReactNode;
}

export function ScrollArea({ children }: ScrollAreaProps) {
  return (
    <div className="ui-scroll-area">
      <Stack gap={8} className="ui-scroll-area-view">
        {children}
      </Stack>
    </div>
  );
}
