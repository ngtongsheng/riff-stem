// The part of a card that takes the room left over and scrolls when its content does not fit.

import { ScrollArea, Stack } from "@ngtongsheng/design-system";
import type { ReactNode } from "react";
import "./card-scroll.css";

interface CardScrollProps {
  children: ReactNode;
}

export function CardScroll({ children }: CardScrollProps) {
  return (
    <div className="ui-card-scroll">
      <ScrollArea className="ui-card-scroll-area">
        <Stack gap={8} className="ui-card-scroll-content">
          {children}
        </Stack>
      </ScrollArea>
    </div>
  );
}
