# hush design language

hush should feel calm: a real photograph, one sheet of frosted glass per job, lots of
air, one accent. This file is the contract for anything drawn in `src/ui/`. Tokens live in
`src/ui/theme.rs`; the glass is in `src/ui/glass.rs`.

## Principles

1. **A real image underneath.** The window background is a photograph (misty forest by
   default). Every surface is glass over that photo, so the app always shows something
   real instead of a flat fill.
2. **One light source, used once.** Glass gets one soft sheen at its top and one 1 px
   light edge. No scattered glows, no coloured blobs, no neon.
3. **One accent.** Pine green `#2E6F5E` marks exactly three things: your sent messages,
   the selected/unread state in the chat list, and the primary action. Everything else is
   ink, muted ink, white and glass.
4. **Text first.** Every text token passes WCAG AA over the darkest and brightest parts of
   the shipped photos (`theme::tests` checks this).
5. **Short, soft motion.** Hover and selection fade in 120-180 ms; nothing bounces.

## Color tokens

| Token | Light | Dark | Use |
|---|---|---|---|
| `ink` | `#151D1A` | `#EEF2F0` | primary text |
| `muted` | `#404A46` | `#B4BEB9` | previews, subtitles, times (>= 4.5:1 on glass) |
| `faint` | `#6E7874` | `#848F8A` | decoration only, never body text |
| `glass` | `#FBFCFB` at 52% | `#101514` at 38% | panel tint over the blurred photo |
| `glass_dense` | `#FBFCFB` at 86% | `#141918` at 86% | popovers, title bar chips |
| `glass_sample` | white | grey 215 | multiplies the blurred photo |
| `veil` | none | `#060A09` at 47% | darkens the photo itself in dark mode |
| `glass_edge` | white 59% | white 12% | the 1 px edge |
| `surface` | white 84% | white 8% | incoming bubbles, raised tiles |
| `control` | white 59% | white 6% | search, composer, pills, segmented control |
| `control_edge` | ink 6% | white 5% | hairline around controls |
| `hover` | white 43% | white 5% | row hover |
| `selected` | accent 13% (on a white tile) | accent 42% | selected chat |
| `hairline` | ink 8% | white 6% | dividers |
| `ACCENT` | `#2E6F5E` | `#2E6F5E` | sent bubbles, badges, primary button (white text: 6.2:1) |
| `accent_text` | `#2E6F5E` | `#8FD3BF` | the accent as small text |

Avatars without a photo are a pastel disc with initials in a deep ink of the same hue
(`theme::avatar_colors`, eight hues, >= 4.5:1). Group sender names use the same hues.

## Glass

egui has no backdrop blur, so the blur is baked:

1. When the background or the theme changes (never per frame), the photo is reduced to
   320 px wide, gently pulled toward the theme's ground (white 40% in light, near-black
   30% in dark, so text keeps its contrast), blurred with a gaussian (sigma 6.5, about 36 px
   at full size), given +18% saturation and uploaded as a second texture.
2. The sharp photo is drawn "cover"-fitted to the window.
3. A glass pane is a rounded `RectShape` textured with the blurred copy, with UVs computed
   from the same cover mapping for the exact screen area it covers. So the pane shows
   precisely the part of the photo behind it, blurred.
4. On top: `veil` (dark only), the `glass` tint, a white sheen fading over the top 40% of
   the pane, and the 1 px `glass_edge` inside the border.
5. Under it: a soft shadow (`shadow`, offset y 18-20, blur 48-56).

Per frame this is a handful of textured quads. Popovers use `glass_dense` because they
sit over other glass, where showing the photo would look like a hole.

Layers, back to front: photo, veil, panes (chat list, conversation, link card), content,
title bar chips, popovers.

## Backgrounds

`Mist` (default), `Coast` and `Lake` are CC0 photos embedded in the binary (credits in
`assets/CREDITS.md`, each under 300 KB). `Soft gradient` is generated: lavender, mint,
peach in light, deep plum and pine in dark. `Plain` is a flat ground. The choice and the
theme (System, Light, Dark) are set in the appearance popover (the sliders button in the
title bar) and saved to `appearance.txt` in the data folder.

## Type

Inter 4.1 (variable, OFL), embedded and cut to Latin, Greek and Cyrillic. Weights come from
the `wght` axis; the system font provider is the fallback for emoji and other scripts.
Sizes of 20 pt and up get -2% letter spacing.

| Role | Size / weight |
|---|---|
| Display (link card title) | 32 / 300 |
| Pane title ("Chats") | 24 / 600 |
| Conversation name | 16 / 600 |
| Row title | 15 / 500, 600 when selected or unread |
| Message body | 14.5 / 400 |
| Preview, subtitle | 13 / 400 |
| Pill, label | 12 / 500 |
| Time, meta | 11-11.5 / 500 |

## Spacing and shape

Spacing scale: 4, 8, 12, 16, 20, 24, 32. The window has a 16 pt margin around the panes and
a 16 pt gap between them.

| Radius | Value | Use |
|---|---|---|
| Card | 28 | the link card |
| Panel | 24 | chat list, conversation, QR tile |
| Tile | 16 | chat rows, popover (20) |
| Bubble | 18, tail 6 | message bubbles |
| Control | 14 | search |
| Pill | full | chips, pills, composer (24), buttons |

Bubbles in a run from one sender (within 5 minutes) hug each other: on the sender's side
only the first keeps a round top corner, and the bottom corner there is the small tail.

## Window chrome

The window has no system decorations (pass `--system-titlebar` to get them back). hush
draws a 44 pt title bar on the photo: a `hush` chip on the left; a chip on the right with
appearance, minimize, maximize/restore and close (close turns red on hover). Dragging the
bar uses the system move loop (`StartDrag`), so Windows snap keeps working; double-click
maximizes. Invisible 5 pt edges and 14 pt corners start a system resize (`BeginResize`).
On Windows, winit keeps the caption and sizing styles on an undecorated window, so
Win+arrow snapping and the DWM shadow stay.

## Components

- **Round buttons**: white with a black glyph for a card's primary action (new code on
  the link card), accent for send, quiet (transparent until hover) in the title bar.
- **Pills**: frosted labels for status ("End-to-end encrypted", "4 unread", day labels).
- **Rows**: 68 pt, 46 pt avatar, title and time on one line, preview and unread badge on
  the next.
- **Composer**: a pill-shaped field with the round accent send button inside it.
- **Popover**: dense glass, segmented theme control, background thumbnails with an accent
  ring on the current one.

## Checking a change

Render every scene in both themes and look at them:

```sh
hush --snapshot out.png --scene conversation [--light] [--background coast]
```

Scenes: `link`, `link-expired`, `chats`, `conversation`, `group`, `settings`. Then update
the references with `UPDATE_SNAPSHOTS=1 cargo test --test ui`.
