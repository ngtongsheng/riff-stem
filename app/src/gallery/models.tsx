// The model card, as in the list and as the main screen's button.

import { ModelCard } from "../design/model-card.tsx";
import { State, States } from "./state.tsx";

const press = () => {};
const FAST = { name: "Fast · KUIELab", sub: "Vocals, instrumental · 15 MB", onPick: press };

export function ModelCardStates() {
  return (
    <>
      <States title="Main screen" ground="surface">
        <State name="opens the list" width={344}>
          <ModelCard {...FAST} selected opens />
        </State>
      </States>
      <div className="gallery-yellow">
        <States title="In the list">
          <State name="selected" width={325}>
            <ModelCard {...FAST} selected />
          </State>
          <State name="other, to remove" width={325}>
            <ModelCard
              name="Best · Mel-Band Roformer"
              sub="Vocals, instrumental · 458 MB"
              action={{ icon: "trash", label: "Remove Best · Mel-Band Roformer", onClick: press }}
              onPick={press}
            />
          </State>
          <State name="other, to download" width={325}>
            <ModelCard
              name="Voc FT"
              sub="Vocals, instrumental · 67 MB"
              action={{ icon: "download", label: "Download Voc FT", onClick: press }}
              onPick={press}
            />
          </State>
          <State name="downloading, 40%" width={325}>
            <ModelCard name="Inst HQ 5" sub="Instrumental, vocals · 59 MB" download={{ value: 0.4 }} onPick={press} />
          </State>
          <State name="downloading, size unknown" width={325}>
            <ModelCard name="Karaoke 2" sub="Instrumental, vocals · 53 MB" download={{}} selected onPick={press} />
          </State>
        </States>
      </div>
    </>
  );
}
