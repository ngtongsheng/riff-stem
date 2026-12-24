// The window: the top bar over the main screen, which is the queue (two columns) and the split settings (one), over
// the player of one song, or over Settings.

import { useState } from "react";
import { markSongReady } from "./api.ts";
import { AddSongs } from "./components/add-songs.tsx";
import { ChooseModel } from "./components/choose-model.tsx";
import { Player } from "./components/player.tsx";
import { Queue } from "./components/queue.tsx";
import { lastExportEnd } from "./components/queue-text.ts";
import { Settings } from "./components/settings.tsx";
import { SplitSettingsCard } from "./components/split-settings.tsx";
import { TopBar } from "./components/top-bar.tsx";
import { type Run, useBackend } from "./components/use-backend.ts";
import { useExports } from "./components/use-exports.ts";
import { useFileDrop } from "./components/use-file-drop.ts";
import { useModelFiles } from "./components/use-model-files.ts";
import "./app.css";

export default function App() {
  const { state, models, reloadModels, error, dismissError, run: runCommand, add, changeSplit } = useBackend();
  const files = useModelFiles(reloadModels);
  const exports = useExports();
  const [adding, setAdding] = useState(false);
  const [choosing, setChoosing] = useState(false);
  const [opened, setOpened] = useState<number>();
  const [settings, setSettings] = useState(false);
  const song = state?.songs.find((candidate) => candidate.id === opened);
  const playable = song?.state === "done" ? song : undefined;
  // A drop goes to the list of "Add songs" while that is open, and nowhere behind "Choose a model", on the player or
  // on Settings.
  useFileDrop(adding || choosing || playable || settings ? null : (paths) => add(paths, []));

  // What a save said on the main screen has been seen when the next thing is asked for.
  const run: Run = (command) => {
    exports.dismissAll();
    runCommand(command);
  };

  // The player's popup has shown how its own save ended; one that is still going tells the main screen.
  const leavePlayer = () => {
    if (opened !== undefined) exports.dismiss(opened);
    setOpened(undefined);
  };

  // A refusal belongs to the screen it was made on, so it does not follow to the next.
  const openSettings = () => {
    leavePlayer();
    dismissError();
    setSettings(true);
  };

  const goHome = () => {
    leavePlayer();
    if (settings) dismissError();
    setSettings(false);
  };

  return (
    <div className="app" data-tauri-drag-region>
      <TopBar onHome={goHome} onSettings={openSettings} settingsOpen={settings} />
      {settings && state ? (
        <Settings
          split={state.split}
          running={state.running}
          error={error}
          onChange={changeSplit}
          run={runCommand}
          reloadModels={reloadModels}
          onBack={goHome}
        />
      ) : playable && state ? (
        <Player
          key={playable.id}
          song={playable}
          model={models.find((model) => model.id === playable.model)}
          exports={exports}
          lastExport={state.export}
          onBack={leavePlayer}
          onSplitAgain={() => {
            leavePlayer();
            runCommand(markSongReady(playable.id));
            setChoosing(true);
          }}
        />
      ) : (
        <main className="app-screen app-columns" data-tauri-drag-region>
          {state && (
            <>
              <Queue
                state={state}
                error={error}
                exported={lastExportEnd(exports.ends.values())}
                run={run}
                onAddSongs={() => setAdding(true)}
                onPlay={setOpened}
              />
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
