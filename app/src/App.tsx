// The main window: the top bar over the queue (two columns) and the split settings (one).

import { useState } from "react";
import { AddSongs } from "./components/add-songs.tsx";
import { ChooseModel } from "./components/choose-model.tsx";
import { Queue } from "./components/queue.tsx";
import { SplitSettingsCard } from "./components/split-settings.tsx";
import { TopBar } from "./components/top-bar.tsx";
import { useBackend } from "./components/use-backend.ts";
import { useFileDrop } from "./components/use-file-drop.ts";
import { useModelFiles } from "./components/use-model-files.ts";
import "./app.css";

export default function App() {
  const { state, models, reloadModels, error, run, add, changeSplit } = useBackend();
  const files = useModelFiles(reloadModels);
  const [adding, setAdding] = useState(false);
  const [choosing, setChoosing] = useState(false);
  // A drop goes to the list of "Add songs" while that is open, and nowhere behind "Choose a model".
  useFileDrop(adding || choosing ? null : (paths) => add(paths, []));

  return (
    <div className="app" data-tauri-drag-region>
      {/* The main screen is the only one so far, so there is nowhere to go back from. */}
      <TopBar onHome={() => {}} />
      <main className="app-columns" data-tauri-drag-region>
        {state && (
          <>
            <Queue state={state} error={error} run={run} onAddSongs={() => setAdding(true)} />
            <SplitSettingsCard
              state={state}
              models={models}
              onChange={changeSplit}
              onChooseModel={() => setChoosing(true)}
              run={run}
            />
          </>
        )}
      </main>
      {adding && <AddSongs onAdd={add} onClose={() => setAdding(false)} run={run} />}
      {choosing && state && (
        <ChooseModel
          state={state}
          models={models}
          files={files}
          reloadModels={reloadModels}
          onChange={changeSplit}
          onClose={() => setChoosing(false)}
        />
      )}
    </div>
  );
}
