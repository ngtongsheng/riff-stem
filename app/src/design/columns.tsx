// Lists side by side in equal columns, each scrolling on its own when there is not room for all of it.

import { Children, type ReactNode } from "react";
import { ScrollArea } from "./scroll-area.tsx";
import "./base.css";
import "./columns.css";

interface ColumnsProps {
  /** One child is one column. */
  children: ReactNode;
}

export function Columns({ children }: ColumnsProps) {
  return (
    <div className="ui-columns">
      {Children.map(children, (column) => (
        <ScrollArea gap="tight">{column}</ScrollArea>
      ))}
    </div>
  );
}
