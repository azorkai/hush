# Asset credits

Everything in `assets/` is embedded into the binary at build time.

## Fonts

| File | Font | License |
|---|---|---|
| `fonts/Inter.ttf` | [Inter](https://github.com/rsms/inter) 4.1 by Rasmus Andersson and the Inter Project Authors | SIL Open Font License 1.1, see `fonts/OFL.txt` |

`Inter.ttf` is a modified copy of `InterVariable.ttf` from the official
[Inter 4.1 release](https://github.com/rsms/inter/releases/tag/v4.1): the optical size
axis is pinned at 14, the weight axis is limited to 300-700, and the glyph set is cut to
Latin, Latin Extended, Greek, Cyrillic, punctuation, currency and arrows (fontTools
`instancer` + `pyftsubset`). Inter's license names no Reserved Font Name, so the family
name is kept. The font stays under the OFL; it is not covered by hush's AGPL license.

## Background photos

All three photos are dedicated to the public domain under
[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). They were originally
published on Unsplash and are mirrored on Wikimedia Commons, where the CC0 dedication is
recorded. They were downscaled and re-encoded as JPEG for hush; EXIF data was dropped.

| File | Title | Photographer | Source |
|---|---|---|---|
| `backgrounds/mist.jpg` | Misty coniferous forest on a slope | Jon Flobrant ([@jonflobrant](https://unsplash.com/@jonflobrant)) | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Misty_coniferous_forest_on_a_slope_(Unsplash).jpg) |
| `backgrounds/coast.jpg` | Misty Mountain Shore | Gustavo Barral ([@gusbahi](https://unsplash.com/@gusbahi)) | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Misty_Mountain_Shore_(Unsplash).jpg) |
| `backgrounds/lake.jpg` | Misty mountains along the lake | s w ([@wengenroad](https://unsplash.com/@wengenroad)) | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Misty_mountains_along_the_lake_(Unsplash).jpg) |

CC0 asks for no attribution; it is given here anyway.

The "Soft gradient" and "Plain" backgrounds are generated in code (`src/ui/glass.rs`).
