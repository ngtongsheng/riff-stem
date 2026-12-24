// One of the three buttons of the window's own top bar.

import { Icon } from "./icon.tsx";
import "./base.css";
import "./window-button.css";

interface WindowButtonProps {
  icon: "minimise" | "maximise" | "close";
  label: string;
  onClick: () => void;
}

export function WindowButton({ icon, label, onClick }: WindowButtonProps) {
  return (
    <button type="button" className="ui-window-button" aria-label={label} onClick={onClick}>
      {/* The square fills its box more than the lines do, so it is a little smaller. */}
      <Icon name={icon} size={icon === "maximise" ? 15 : 16} />
    </button>
  );
}
