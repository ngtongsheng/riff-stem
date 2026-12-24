// The window's own title bar. Its empty ground drags the window.

import { getCurrentWindow } from "@tauri-apps/api/window";
import { Button } from "../design/button.tsx";
import { WindowButton } from "../design/window-button.tsx";
import { Wordmark } from "../design/wordmark.tsx";
import "./top-bar.css";

interface TopBarProps {
  onHome: () => void;
}

export function TopBar({ onHome }: TopBarProps) {
  return (
    <header className="top-bar" data-tauri-drag-region>
      <Wordmark onClick={onHome} />
      <div className="top-bar-end" data-tauri-drag-region>
        {/* The Settings screen is not built yet (docs/debt.md). */}
        <Button tone="quiet" icon="settings" ringed>
          Settings
        </Button>
        <WindowButton icon="minimise" label="Minimise" onClick={() => getCurrentWindow().minimize()} />
        <WindowButton icon="maximise" label="Maximise" onClick={() => getCurrentWindow().toggleMaximize()} />
        <WindowButton icon="close" label="Close" onClick={() => getCurrentWindow().close()} />
      </div>
    </header>
  );
}
