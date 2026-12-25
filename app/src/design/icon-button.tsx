// A button that is only an icon: remove, close, download, and the grey ones that go back or work the window.

import type { ComponentProps } from "react";
import { classNames } from "./class-names.ts";
import { Icon, type IconName } from "./icon.tsx";
import "./base.css";
import "./icon-button.css";

// The drawing's size in px by its word; left out it is 18. `maximise` is for the square, which fills its box more.
const SIZES = { small: 14, maximise: 15, medium: 16 } as const;

interface IconButtonProps extends ComponentProps<"button"> {
  icon: IconName;
  /** The accessible name. */
  label: string;
  /** The drawing's size; the button is always a full control. */
  size?: keyof typeof SIZES;
  /** `quiet` is grey, for one that stands on the page. */
  tone?: "quiet";
}

export function IconButton({ icon, label, size, tone, className, ...button }: IconButtonProps) {
  return (
    <button
      type="button"
      {...button}
      className={classNames("ui-icon-button", tone && `ui-icon-button-${tone}`, className)}
      aria-label={label}
    >
      <Icon name={icon} size={size ? SIZES[size] : 18} />
    </button>
  );
}
