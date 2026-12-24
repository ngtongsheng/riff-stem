// A button that is only an icon, with no ground: remove, close, download.

import type { ComponentProps } from "react";
import { classNames } from "./class-names.ts";
import { Icon, type IconName } from "./icon.tsx";
import "./base.css";
import "./icon-button.css";

interface IconButtonProps extends ComponentProps<"button"> {
  icon: IconName;
  /** The accessible name. */
  label: string;
  /** The drawing's size in px; the button is always a full control. */
  size?: 14 | 16 | 18;
}

export function IconButton({ icon, label, size = 18, className, ...button }: IconButtonProps) {
  return (
    <button type="button" {...button} className={classNames("ui-icon-button", className)} aria-label={label}>
      <Icon name={icon} size={size} />
    </button>
  );
}
