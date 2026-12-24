// A button that is only an icon: remove, close, download, and the grey ones that go back or work the window.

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
  size?: 14 | 15 | 16 | 18;
  /** `quiet` is grey, for one that stands on the page. */
  tone?: "quiet";
}

export function IconButton({ icon, label, size = 18, tone, className, ...button }: IconButtonProps) {
  return (
    <button
      type="button"
      {...button}
      className={classNames("ui-icon-button", tone && `ui-icon-button-${tone}`, className)}
      aria-label={label}
    >
      <Icon name={icon} size={size} />
    </button>
  );
}
