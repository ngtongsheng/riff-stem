// A download's progress: the library's bar, yellow as its badge is.

import { ProgressBar, Stack } from "@ngtongsheng/design-system";
import "./base.css";
import "./download-bar.css";

interface DownloadBarProps {
  /** The accessible name. */
  label: string;
  /** 0 to 1. Left out: the length is not known yet, and the bar keeps moving. */
  value?: number;
}

export function DownloadBar({ label, value }: DownloadBarProps) {
  return (
    <Stack gap={8} className="ui-download-bar">
      <ProgressBar label={label} value={value} />
    </Stack>
  );
}
