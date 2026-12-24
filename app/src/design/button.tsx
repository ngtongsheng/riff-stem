// A button with text, and an icon before it where it has one.

import type { ComponentProps } from "react";
import { classNames } from "./class-names.ts";
import { Icon, type IconName } from "./icon.tsx";
import "./base.css";
import "./button.css";

interface ButtonProps extends ComponentProps<"button"> {
  /**
   * `black` is the main action of its card; `quiet` is grey, for any other. On a coloured card the others are
   * `white`, and `danger` is white with red text, for one that deletes.
   */
  tone: "black" | "quiet" | "white" | "danger";
  icon?: IconName;
  /** Keeps room for a 2px ring, as the header's Settings button does; `aria-current="page"` shows it. */
  ringed?: boolean;
}

export function Button({ tone, icon, ringed, className, children, ...button }: ButtonProps) {
  return (
    <button
      type="button"
      {...button}
      className={classNames("ui-button", `ui-button-${tone}`, ringed && "ui-button-ringed", className)}
    >
      {icon && <Icon name={icon} size={18} />}
      {children}
    </button>
  );
}
