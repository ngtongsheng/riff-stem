// The headings: a screen's or card's title, and the name of a section inside a card.

import type { ReactNode } from "react";
import "./base.css";
import "./heading.css";

interface HeadingProps {
  level: "page" | "section";
  children: ReactNode;
}

export function Heading({ level, children }: HeadingProps) {
  const Tag = level === "section" ? "h3" : "h2";
  return <Tag className={`ui-heading ui-heading-${level}`}>{children}</Tag>;
}
