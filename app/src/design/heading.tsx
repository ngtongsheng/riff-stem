// The headings: a screen's or card's title, the name of a section inside a card, and a card's large figure.

import type { ReactNode } from "react";
import { Caption } from "./caption.tsx";
import "./base.css";
import "./heading.css";

type HeadingProps = { children: ReactNode } & (
  | { level: "page" | "section" }
  /** The caption stands on the figure's baseline. */
  | { level: "figure"; caption?: string }
);

export function Heading(props: HeadingProps) {
  const { level, children } = props;
  const Tag = level === "section" ? "h3" : "h2";
  const heading = <Tag className={`ui-heading ui-heading-${level}`}>{children}</Tag>;
  if (props.level !== "figure") return heading;
  return (
    <div className="ui-heading-row">
      {heading}
      {props.caption && <Caption tone="strong">{props.caption}</Caption>}
    </div>
  );
}
