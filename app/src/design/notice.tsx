// One line that says what went wrong, what the user should know, or what is done.

import { Icon } from "./icon.tsx";
import "./base.css";
import "./notice.css";

interface NoticeProps {
  tone: "warning" | "error" | "done";
  children: string;
}

export function Notice({ tone, children }: NoticeProps) {
  return (
    <div className={`ui-notice ui-notice-${tone}`} role={tone === "error" ? "alert" : "status"}>
      <Icon name="info" size={16} />
      <span title={children}>{children}</span>
    </div>
  );
}
