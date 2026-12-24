// The row over a screen that is opened from the main one: Back, then the screen's title and what stands beside it.

import type { ReactNode } from "react";
import { IconButton } from "../design/icon-button.tsx";
import "./screen-head.css";

interface ScreenHeadProps {
  onBack: () => void;
  children: ReactNode;
}

export function ScreenHead({ onBack, children }: ScreenHeadProps) {
  return (
    <div className="screen-head" data-tauri-drag-region>
      <IconButton tone="quiet" icon="arrow-left" label="Back" onClick={onBack} />
      {children}
    </div>
  );
}
