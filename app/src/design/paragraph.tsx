// A sentence or two that a screen or dialog says: what a press does, why something cannot be done.

import "./base.css";
import "./paragraph.css";

interface ParagraphProps {
  children: string;
}

export function Paragraph({ children }: ParagraphProps) {
  return <p className="ui-paragraph">{children}</p>;
}
