// What the "Add songs" window holds, and where files go.

import { Card } from "@ngtongsheng/design-system";
import { FileCard } from "../design/file-card.tsx";
import { PathField } from "../design/path-field.tsx";
import { State, States } from "./state.tsx";

const press = () => {};
export function FileCardStates() {
  return (
    <States ground="surface">
      <State name="file" width={480}>
        <FileCard name="Glass Harbor" onRemove={press} />
      </State>
      <State name="long name" width={240}>
        <FileCard name="North Window, the long evening version" onRemove={press} />
      </State>
    </States>
  );
}

export function PathFieldStates() {
  return (
    <States ground="surface">
      <State name="save to" width={732}>
        <PathField text="Save to Music\Stems" onBrowse={press} />
      </State>
      <State name="one song" width={344}>
        <PathField text="Music\Stems\Midnight Drive" onBrowse={press} />
      </State>
      <State name="long path" width={344}>
        <PathField text="D:\Projects\Rehearsal recordings\Stems\Midnight Drive" onBrowse={press} />
      </State>
      <State name="white, to change a long folder" width={454}>
        <Card hue="coral">
          <PathField
            tone="white"
            action="Change"
            text={"D:\\Rehearsal recordings\\Band archive\\Long evening sessions\\Stem models\\sstem"}
            onBrowse={press}
          />
        </Card>
      </State>
    </States>
  );
}
