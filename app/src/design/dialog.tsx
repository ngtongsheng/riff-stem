// A modal window over a scrim, on the native dialog: the rest of the app is inert while it is open, and whatever had
// the keyboard gets it back. Mount it to open it.

import { Button } from "@ngtongsheng/design-system";
import { type ReactNode, useLayoutEffect, useRef } from "react";
import { Heading } from "./heading.tsx";
import "./base.css";
import "./dialog.css";

interface DialogProps {
  title: string;
  tone: "white" | "yellow";
  size: "narrow" | "wide";
  /** The close button or Escape. */
  onClose: () => void;
  /** While something goes on that closing would not stop: the close button is grey and Escape does nothing. */
  locked?: boolean;
  children: ReactNode;
}

export function Dialog({ title, tone, size, onClose, locked, children }: DialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    const element = dialog.current;
    element?.showModal();
    // Not on the close button: a ring there would be the first thing seen.
    element?.focus();
    // Closing while still in the page is what hands the keyboard back.
    return () => element?.close();
  }, []);

  return (
    <dialog
      ref={dialog}
      className={`ui-dialog ui-dialog-${tone} ui-dialog-${size}`}
      aria-label={title}
      tabIndex={-1}
      // Without it a second Escape closes the dialog whatever `onCancel` says.
      closedby={locked ? "none" : "closerequest"}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      // The browser closes it anyway on a second Escape with nothing in between.
      onClose={(event) => {
        if (!event.currentTarget.open) onClose();
      }}
    >
      <header className="ui-dialog-head">
        <Heading level="page">{title}</Heading>
        <Button
          iconOnly
          size="small"
          tone={tone === "white" ? "quiet" : "white"}
          icon="close"
          label="Close"
          disabled={locked}
          onClick={onClose}
        />
      </header>
      <div className="ui-dialog-body">{children}</div>
    </dialog>
  );
}
