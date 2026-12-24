// The window: the top bar over the main screen, which is the queue (two columns) and the split settings (one), or
// over the player of one song.

import { useState } from "react";
import { markSongReady } from "./api.ts";
import { AddSongs } from "./components/add-songs.tsx";
import { ChooseModel } from "./components/choose-model.tsx";
import { Player } from "./components/player.tsx";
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
  const [opened, setOpened] = useState<number>();
  const song = state?.songs.find((candidate) => candidate.id === opened);
  const playable = song?.state === "done" ? song : undefined;
  // A drop goes to the list of "Add songs" while that is open, and nowhere behind "Choose a model" or on the player.
  useFileDrop(adding || choosing || playable ? null : (paths) => add(paths, []));

  return (
    <div className="app" data-tauri-drag-region>
      <TopBar onHome={() => setOpened(undefined)} />
      {playable && state ? (
        <Player
          key={playable.id}
          song={playable}
          model={models.find((model) => model.id === playable.model)}
          lastExport={state.export}
          onBack={() => setOpened(undefined)}
          onSplitAgain={() => {
            setOpened(undefined);
            run(markSongReady(playable.id));
            setChoosing(true);
          }}
        />
      ) : (
        <main className="app-columns" data-tauri-drag-region>
          {state && (
            <>
              <Queue state={state} error={error} run={run} onAddSongs={() => setAdding(true)} onPlay={setOpened} />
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
      )}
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
