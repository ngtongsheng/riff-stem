// What the "Add songs" window holds.

import { FileCard } from "../design/file-card.tsx";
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
