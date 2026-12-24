// A button with text, and an icon before it where it has one.

import type { ComponentProps } from "react";
import { classNames } from "./class-names.ts";
import { Icon, type IconName } from "./icon.tsx";
import "./base.css";
import "./button.css";

interface ButtonProps extends ComponentProps<"button"> {
  /** `black` is the main action of its card; `quiet` is grey, for any other. */
  tone: "black" | "quiet";
  icon?: IconName;
}

export function Button({ tone, icon, className, children, ...button }: ButtonProps) {
  return (
    <button type="button" {...button} className={classNames("ui-button", `ui-button-${tone}`, className)}>
      {icon && <Icon name={icon} size={18} />}
      {children}
    </button>
  );
}
