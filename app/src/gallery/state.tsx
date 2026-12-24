// How the gallery lays states out: each under its name, side by side.

import type { ReactNode } from "react";

interface StateProps {
  name: string;
  /** In px, where the part takes its container's. */
  width?: number;
  children: ReactNode;
}

export function State({ name, width, children }: StateProps) {
  return (
    <figure className={width ? "gallery-state gallery-state-stretch" : "gallery-state"} style={{ width }}>
      {children}
      <figcaption>{name}</figcaption>
    </figure>
  );
}

interface StatesProps {
  title?: string;
  /** Parts that sit on a card in the app are shown on white. */
  ground?: "surface";
  children: ReactNode;
}

export function States({ title, ground, children }: StatesProps) {
  return (
    <section>
      {title && <h2>{title}</h2>}
      <div className={ground ? "gallery-states gallery-ground-surface" : "gallery-states"}>{children}</div>
    </section>
  );
}
