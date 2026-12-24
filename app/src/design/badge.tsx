// A song's status, at one width whatever the word.

import type { ReactNode } from "react";
import type { StatusTone } from "./status-tone.ts";
import "./base.css";
import "./badge.css";

interface BadgeProps {
  tone: StatusTone;
  children: ReactNode;
}

export function Badge({ tone, children }: BadgeProps) {
  return <span className={`ui-badge ui-badge-${tone}`}>{children}</span>;
}
