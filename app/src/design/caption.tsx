// A short text on a row of controls: the model's name, a time.

import "./base.css";
import "./caption.css";

interface CaptionProps {
  /** `soft` is the quieter one, for what does not change. */
  tone: "strong" | "soft";
  children: string;
}

export function Caption({ tone, children }: CaptionProps) {
  return <span className={`ui-caption ui-caption-${tone}`}>{children}</span>;
}
