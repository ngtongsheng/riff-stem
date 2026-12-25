// One line of notice. The library cuts a long one, so the whole text is in the title of the box around it.

import { Notice, type NoticeTone, Stack } from "@ngtongsheng/design-system";
import "./notice-line.css";

interface NoticeLineProps {
  tone: NoticeTone;
  text: string;
}

export function NoticeLine({ tone, text }: NoticeLineProps) {
  return (
    <Stack gap={8} className="notice-line" title={text}>
      <Notice tone={tone} text={text} />
    </Stack>
  );
}
