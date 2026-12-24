// The window's own title bar. Its empty ground drags the window.

import { getCurrentWindow } from "@tauri-apps/api/window";
import { Button } from "../design/button.tsx";
import { IconButton } from "../design/icon-button.tsx";
import { Wordmark } from "../design/wordmark.tsx";
import "./top-bar.css";

interface TopBarProps {
  onHome: () => void;
  onSettings: () => void;
  settingsOpen: boolean;
}

export function TopBar({ onHome, onSettings, settingsOpen }: TopBarProps) {
  return (
    <header className="top-bar" data-tauri-drag-region>
      <Wordmark onClick={onHome} />
      <div className="top-bar-end" data-tauri-drag-region>
        <Button
          tone="quiet"
          icon="settings"
          ringed
          aria-current={settingsOpen ? "page" : undefined}
          onClick={onSettings}
        >
          Settings
        </Button>
        <IconButton
          tone="quiet"
          icon="minimise"
          size={16}
          label="Minimise"
          onClick={() => getCurrentWindow().minimize()}
        />
        {/* The square fills its box more than the lines do, so it is a little smaller. */}
        <IconButton
          tone="quiet"
          icon="maximise"
          size={15}
          label="Maximise"
          onClick={() => getCurrentWindow().toggleMaximize()}
        />
        <IconButton tone="quiet" icon="close" size={16} label="Close" onClick={() => getCurrentWindow().close()} />
      </div>
    </header>
  );
}
