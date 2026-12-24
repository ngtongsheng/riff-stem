// The two headings: a card's title and the name of a section inside a card.

import type { ReactNode } from "react";
import "./base.css";
import "./heading.css";

interface HeadingProps {
  level: "page" | "section";
  children: ReactNode;
}

export function Heading({ level, children }: HeadingProps) {
  const Tag = level === "page" ? "h2" : "h3";
  return <Tag className={`ui-heading ui-heading-${level}`}>{children}</Tag>;
}
