// A card's large figure, with a fact on its baseline.

import { Caption } from "./caption.tsx";
import "./base.css";
import "./figure.css";

interface FigureProps {
  text: string;
  hint?: string;
}

export function Figure({ text, hint }: FigureProps) {
  return (
    <div className="ui-figure">
      <h2 className="ui-figure-text">{text}</h2>
      {hint && <Caption tone="strong">{hint}</Caption>}
    </div>
  );
}
