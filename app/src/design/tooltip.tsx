// An info icon whose note stands in a black bubble above it, on hover and on keyboard focus.

import { Icon } from "@ngtongsheng/design-system";
import { useId } from "react";
import { classNames } from "./class-names.ts";
import "./base.css";
import "./tooltip.css";

interface TooltipProps {
  /** A line break in it is kept. */
  text: string;
  /** The icon's accessible name, such as "About Window". */
  label: string;
  /** Shown without hover or focus, for the gallery and pictures. */
  open?: boolean;
}

export function Tooltip({ text, label, open }: TooltipProps) {
  const bubble = useId();
  return (
    <span className={classNames("ui-tooltip", open && "ui-tooltip-open")}>
      <button type="button" className="ui-tooltip-icon" aria-label={label} aria-describedby={bubble}>
        <Icon name="info" size={14} />
      </button>
      <span id={bubble} role="tooltip" className="ui-tooltip-bubble">
        {text}
      </span>
    </span>
  );
}
