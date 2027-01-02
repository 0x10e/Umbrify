# Third-party code in this repository

umbrify is not affiliated with or endorsed by Spotify.

umbrify is a modified version of [gravify](https://github.com/LoreanXavier/gravify) 0.9.1. gravify's own code is
Copyright (c) 2026 LoreanXavier and licensed under the GNU General Public License, version 3 or later (`LICENSE`). The
changes that make it umbrify are Copyright (c) 2027 oxeldev, under the same license and with the same additional permission
as below. They began on 1 January 2027 and are listed in `CHANGELOG.md`. LoreanXavier has no part in umbrify and does not
answer for it. The code below keeps its own licenses.

| Path | Origin | License |
| --- | --- | --- |
| `borrowed/rustify-core`, `-player`, `-audio` | [Rustify](https://github.com/Davidonchik/rustify) at `baf7bda` | MIT, `borrowed/LICENSE-rustify` |
| `borrowed/rustify-core/src/playplay` | Same, with data from [SpotiRip-Lossless](https://github.com/mcbabel/SpotiRip-Lossless) | Data: CC BY-NC-SA 4.0, see `playplay/data/NOTICE.md` |
| `vendor/rust-glass` | [rust-glass](https://github.com/MasterKPG/rust-glass) 0.4.0 with Rustify's patches and many changes | MIT or Apache-2.0 |
| The bend of the glass in `vendor/rust-glass/src/gpu/glass.wgsl` | [liquid-rust](https://github.com/al1h3n/liquid-rust), Copyright (c) 2026 al1h3n | MIT, `crates/umbrify-release/licenses/liquid-rust.txt` |
| `assets/fonts` | [Figtree](https://github.com/erikdkennedy/figtree), Copyright 2022 The Figtree Project Authors, changed by `tools/fonts.py` | SIL Open Font License 1.1, `assets/fonts/OFL.txt` |
| `vendor/symphonia-codec-vorbis` | [Symphonia](https://github.com/pdeljanov/Symphonia) 0.5.5 with one change | MPL-2.0 |

## The name and the icon

Under section 7(e) of the GNU GPL version 3, the license of umbrify's own changes gives no right to use the name "umbrify" or
its icon as a mark. Whoever publishes a changed version gives it a name and an icon of its own.

## The PlayPlay module

`borrowed/rustify-core/src/playplay` contains data under CC BY-NC-SA 4.0, whose terms do not fit the GPL. Therefore:

> Additional permission under GNU GPL version 3 section 7
>
> If you modify this program, or any covered work, by linking or combining it with the PlayPlay module (or a modified
> version of that module), containing parts covered by the terms of the Creative Commons
> Attribution-NonCommercial-ShareAlike 4.0 International license, the licensors of this program grant you additional
> permission to convey the resulting work.

The permission covers gravify's own code and the changes of umbrify. It changes nothing about the data:
whoever passes on a copy that contains it has to keep to its license, also to its condition against commercial use. Code of others under the GPL can only be added if
its authors give the same permission.

When a borrowed module is gone, its row goes too. Progress is in `docs/independence.md`.
