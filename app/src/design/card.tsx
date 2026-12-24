// A box that stacks its content.

import type { ReactNode } from "react";
import { classNames } from "./class-names.ts";
import "./base.css";
import "./card.css";

interface CardProps {
  /**
   * `surface` is a white card on the page, `blue` and `coral` are the roomier coloured ones; `group` holds rows on a
   * card; `bar` is a white row of controls.
   */
  tone: "surface" | "blue" | "coral" | "group" | "bar";
  /** For the screen's layout only. */
  className?: string;
  children?: ReactNode;
}

export function Card({ tone, className, children }: CardProps) {
  const Box = tone === "group" ? "div" : "section";
  return <Box className={classNames("ui-card", `ui-card-${tone}`, className)}>{children}</Box>;
}
