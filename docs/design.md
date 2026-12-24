# Design rules

Read before any change in `app/`. The look lives in code: tokens in `app/src/design/tokens.css`, parts in
`app/src/design/`, every part in every state in the gallery (`app/gallery.html`). The approved screens in
`~/friday/docs/8-riff-stem/programs/3-app-and-sing/assets/design/` are the reference for look and behaviour; the code
wins once it ships. The style base is riff-mix's design system; where they differ, the screens win.

## Principles
- One main action per card, black. Every other button is grey or only an icon.
- All controls are 44 px high with 12 px corners.
- A state shows as a picture: a coloured badge of fixed width and a progress bar. No percentages, no times, no captions.
- Colour means something: it marks a status or a stem lane. Grounds and bars are neutral, but for the two cards of
  Settings.
- A control that cannot act yet is grey with `--ink-disabled`, not hidden.
- Font is Bricolage Grotesque Variable from the npm package, never a web URL.
- Reduced motion stops movement, never the state change.

## Tokens (`app/src/design/tokens.css`)
Use `var(--name)` outside `app/src/design/`. A screen's own layout length or width is a token too.

| Role | Tokens |
|---|---|
| Text | `--ink`, `--ink-soft` (secondary), `--ink-disabled` |
| Grounds | `--page`, `--surface` (cards), `--neutral` (quiet buttons), `--group` (rows on a card), `--ground-blue` and `--ground-coral` (the cards of Settings), `--track`, `--track-off` (switch) |
| Status | `--status-downloading`, `--status-splitting`, `--status-done`, `--danger`; Ready uses `--track` |
| Keyboard focus | `--focus-ring`, 2 px off what it goes round |
| Stem lanes | `--lane-yellow`, `--lane-green` |
| Over other content | `--wave-faded`, `--drop-edge`, `--surface-faint`, `--surface-wash`, `--surface-strong`, `--surface-thin`, `--surface-veil`, `--scrim` |
| Type | `--font-app`; `--text-small` 12, `--text-label` 13, `--text-name` 14, `--text-song` 15, `--text-drop` 18, `--text-title` 22, `--text-display` 36 px; `--weight-text` 600, `--weight-label` 700, `--weight-section` 750, `--weight-title` 800 |
| Sizes | `--size-control` 44, `--size-bar` 10 px; `--opacity-off` for a stem left out |
| Corners | `--radius-bar` 4, `--radius-control` 12, `--radius-group` 16, `--radius-card` 20 px, `--radius-pill` |
| Spacing | `--gap-tight` 8, `--gap-wide` 12, `--pad-card` 16 px |
| Window edges | `--pad-window` 24, `--pad-window-bottom` 20, `--pad-bar-top` 14, `--pad-bar-bottom` 10, `--gap-title` 4, `--pad-title-top` 6, `--pad-title-bottom` 14 px |
| Motion | `--motion-slide`, `--motion-sweep`; 0 ms under reduced motion |

A part's own dimensions (the 112 x 26 badge) stay in its CSS; they become a token when a second file needs them.

## Parts (`app/src/design/`)
One file per part, its CSS in a file of the same name. The gallery shows each one.

| Job | Part | Main props |
|---|---|---|
| Icon | `Icon` | `name` (`IconName`, list in `icon.tsx`, only icons on the screens), `size` |
| Action with text | `Button` | `tone`: black, quiet; white, danger on a coloured card; `icon`; `disabled`; `ringed` (the header's Settings, `aria-current="page"` while its screen is open) |
| Action with only an icon | `IconButton` | `icon`, `label`, `size`: 14, 15, 16, 18; `tone`: quiet (grey, on the page: Back and the window's buttons) |
| The app's name, goes to the main screen | `Wordmark` | `onClick` |
| Box that stacks content | `Card` | `tone`: surface (white), blue and coral (coloured, 24 px padding), group (rows on a card), bar (white row of controls, popups stand above it) |
| Short text on a row of controls | `Caption` | `tone`: strong, soft |
| Card title, section name, large figure | `Heading` | `level`: page, section, figure; `caption` (on a figure's baseline) |
| The part of a card that scrolls | `ScrollArea` | `gap`: tight, wide; a box with less padding than a card sets `--scroll-reach` |
| Lists side by side, each scrolling | `Columns` | one child per column |
| A song in the queue | `SongRow` | `name`, `play`, `badge`, `progress` or `reason`, `remove` |
| Where there is nothing yet | `Hint` | one line of text |
| A sentence or two on a card or in a dialog | `Paragraph` | one string, wraps |
| Song status | `Badge` | `tone`: `StatusTone` |
| How far a song or a save is | `ProgressBar` | `label`, `tone`: `StatusTone` or saving; `value` 0 to 1, left out while unknown; saving is as high as the button it replaces |
| Play a song | `PlayButton` | `playing`, `label`, `disabled` |
| On / off row | `Switch` | `name`, `on`, `tooltip`, `onFlip` |
| Number on a track, seek bar | `Slider` | `label`, `value`, `min`, `max`, `step` (`any` for a time), `valueText`, `disabled`, `onChange` |
| Slider with name and value | `LabelledSlider` | `name`, `tooltip` or `row` (side by side), and `Slider`'s |
| Name, tooltip and value over any control | `Field` | `name`, `tooltip`, `value` |
| One of a few | `Segments` | `label`, `options`, `text` (an option's words), `value`, `unavailable` (grey), `onPick` |
| Keep a stem | `StemToggle` | `name`, `tone`: yellow, green; `on`, `onFlip` |
| Info note | `Tooltip` | `text`, `label`, `open` (for pictures) |
| A model; the main screen's model button | `ModelCard` | `name`, `sub`, `selected`, `download`, `action`, `opens`, `onPick` |
| Modal window; mount to open | `Dialog` | `title`, `tone`: white, yellow; `size`: narrow 520, wide 1040 px; `onClose`, `locked` while it cannot be left |
| Window above its button; mount to open, in the positioned box that holds the button | `Popup` | `label`, `onClose` |
| Drop or browse for songs | `DropZone` | `title`, `hint`, `over`, `roomy`, `onBrowse` |
| One line of text input | `TextField` | `label`, `error`, and `input`'s |
| A chosen file | `FileCard` | `name`, `onRemove` |
| Folder with Browse or Change | `PathField` | `text`, `onBrowse`, `action`: Browse, Change; `tone`: white |
| One line of warning, error or success | `Notice` | `tone`: warning, error, done |
| A stem in the player | `Lane` | `name`, `tone`, `buttons`, `volume`, the waveform |
| Mute, solo | `LaneButton` | `letter`: M, S; `label`, `on`, `onFlip` |
| A stem's picture | `Waveform` | `peaks` (`WAVEFORM_BARS`), `played` 0 to 1, `faded` |
| Graphics memory as blocks, with legend; fills the height left | `MemoryBlocks` | `totalGb`, `inUseGb`, `limitGb` (null for none) |
| Three parts of a whole, sized by share; fills the height left | `SizeTiles` | `tiles`: three of `name`, `text`, `size` |

Not parts: `base.css` (page ground, font, focus ring; each part imports it), `class-names.ts`, `status-tone.ts`,
`lane-tone.ts` (a stem's colour goes by its place in the model, on every screen), `memory-grid.ts` (GB to blocks),
`tile-ranks.ts` (order and shares of the size tiles).

## Adding a part
1. Write `app/src/design/<name>.tsx` with `<name>.css`. Export one capitalised component. Import `base.css`. Colours, fonts
   and shared sizes come from tokens.
2. Add its states to the file of `app/src/gallery/` that holds its kind (`controls`, `boxes`, `choices`, `models`,
   `inputs`, `overlays`, `player`, `settings`) and register it in `app/src/gallery/parts.ts`.
3. Run `pnpm --dir app test`: `parts.test.ts` fails when a part exported from `design/` has no gallery section, or a
   section has no part.
4. Check the gallery at `pnpm --dir app gallery`, section by section: `gallery.html?section=<Name>`.
5. Add the part to the table above.

## Do
- Compose screens from parts. CSS beside a screen is layout only.
- Extend a part when it needs a new state, and show that state in the gallery first.
- Use a token for every colour, font, length and motion time outside `design/`.

## Do not
- No raw `<button>`, `<input>`, `<select>`, `<textarea>`, `<dialog>` or `<progress>` in a screen.
- No ignore comments for `check:design`. A needed value becomes a token.
- No second copy of a part's CSS, and no screen styling that overrides a part's look.
- No generic AI look: no purple gradients, no glass blur, no emoji as icons.
- No Storybook, no CSS framework, no token build step.

## Checks
- `pnpm --dir app check:design` (run by `bash scripts/check-app.sh`): everywhere outside `design/` it finds colour
  literals, `font-size` and `font-family`. Outside `design/` and `gallery/` it also finds `px`, `rem` and `em` lengths
  (bare numbers in a TSX style count) and raw controls. Tests: `app/scripts/check-design.test.mjs`.
- `pnpm --dir app test`: includes the gallery coverage test.
- `pnpm --dir app check` (Biome), `typecheck` and `build`, all in `scripts/check-app.sh`.
