<div align="center">

<img src="docs/media/banner.webp" alt="umbrify, a light, native music client you can shape to your taste. Below it a playlist in the program" width="100%">

**An unofficial Spotify client for Windows, Linux and macOS. A native program in Rust, not a web page in a window.**

[Download](#install) · [What it can do](#what-it-can-do) · [Make it yours](#make-it-yours) · [Rules and risks](#rules-and-risks) · [License](#license)

</div>

> [!IMPORTANT]
> umbrify is a hobby project. It is not made by, connected to or endorsed by Spotify, and using an unofficial client can
> break Spotify's terms. Please read [Rules and risks](#rules-and-risks) before you use or share it.

umbrify has the pages and controls of the Spotify desktop client in the places you know, and draws its window itself,
without a browser inside. [What is new](CHANGELOG.md)

<img src="docs/media/demo.webp" alt="An album grows out of its cover on Home, its songs scroll, and the window changes to two other themes" width="100%">

| | |
| --- | --- |
| <img src="docs/media/home.webp" alt="Home with playlists and albums, the library on the left and the player below"> | <img src="docs/media/playlist.webp" alt="A playlist, with the song that plays in the panel on the right"> |
| Home | A playlist and the song that plays |
| <img src="docs/media/album.webp" alt="An album with its songs"> | <img src="docs/media/lyrics.webp" alt="Lyrics in large letters beside the cover, each line with its translation below"> |
| An album | Lyrics with a translation |

The songs, artists and covers in all pictures are invented.

## Make it yours

**Four interface modes** change the whole window with one click, in every theme. In Liquid Glass the player floats over the
pages and bends what passes below it. Deck turns the layout around, with the player on top and
the library on the right. Compact shows as much as possible at once. Efficient is for weak or busy PCs:
no backdrop, no movement, no moving covers, and the song's line moves once a second.

<img src="docs/media/glass.webp" alt="An album in Liquid Glass: its songs bend below the player, which floats over the panels" width="100%">

<img src="docs/media/modes.webp" alt="The same album in each of the interface modes: Liquid Glass, Deck, Compact and Efficient" width="100%">

**28 themes,** many with several color schemes, and another one by night if you like.

<img src="docs/media/themes.webp" alt="The same album page in the themes umbrify, Sunset, Blossom, Deep Sea, Espresso and Phosphor" width="100%">

**An editor** makes a whole palette from one color or from the cover that plays, has ready layouts, "Surprise me", and Undo
and Redo. It can also import the colors of a Spicetify theme. [How themes work](docs/themes.md)

<img src="docs/media/editor.webp" alt="The theme editor with its quick start and the colors" width="100%">

## What it can do

- **Music and more:** Home, Search, your library with folders, playlists, albums, artists, podcasts, audiobooks and concerts.
- **Playing:** queue, shuffle, Smart Shuffle, crossfade, equalizer, playlist mixing, local files and full screen. On
  Windows there is also a miniplayer. Where Spotify has no transition for two songs of a mixed playlist, umbrify makes
  one from their tempo, key and shape.
- **Spotify Connect, both ways:** umbrify controls your phone or speaker, and your phone controls umbrify.
- **Friends:** see what they listen to, and start or join a Jam.

## What is different from the official client

- **Pages open out of what you clicked.** The cover grows into the page and shrinks back when you leave. "Reduce motion"
  in the settings turns this off, and moving covers too.
- **Home is there at once** when you start umbrify again: it shows what it had the last time until Spotify answers.
- **Umbra**, the cat in the icon, is the play button. His eyes are the pause bars. They turn into the
  triangle when you pause. A larger one nods to the beat beside the song and sleeps while it is paused. You can turn
  the larger one off in the settings.
- **The line of the song** shows its shape, thin where it is quiet and thick where it is loud, and the window takes the
  color of the cover that plays. This and Umbra as the play button belong to the theme umbrify, which a new installation
  starts with. The theme Original looks like the official client.
- **Extensions.** 31 are included, all off until you switch them on: change key and tempo, repeat a part of a song, limit
  the volume, copy a playlist as a table, hide promotions, keep games smooth, choose keys of your own, see what you
  listened to and more. Those you may know from Spicetify are under "Known from Spicetify", built anew here. You can add
  your own in JavaScript. They run in a sandbox and ask before they may do anything. [How extensions work](docs/extensions.md)
- **Your own player.** Pick its shape and which buttons it shows. The cover turns after the mouse like a card in the hand.
- **Lyrics** have a place of their own and three styles: flowing lines, one large line in a spotlight, or a poster. For songs
  without lyrics on Spotify, umbrify looks at LRCLIB and Genius, and words without times can be timed by tapping along. A translation can stand below each line. Where Spotify has none,
  umbrify translates on your PC and downloads the language for it first. You can choose an online service instead.
- **Middle click scrolls** everywhere, as in a browser.
- **Updates install themselves** while the window is hidden and nothing plays. Every one is signed, and umbrify takes no
  other. If a new version does not start, the one before comes back. Nightly gets every change first and can have more
  faults. [How updates work](docs/updates.md)
- **23 languages:** Czech, Danish, Dutch, English, French, German, Hungarian, Indonesian, Italian, Japanese, Korean,
  Norwegian, Polish, Brazilian Portuguese, Romanian, Russian, Simplified and Traditional Chinese, Spanish, Swedish,
  Turkish, Ukrainian and Vietnamese. All but English and Turkish were translated by AI, and nobody who speaks them has
  checked them yet. [Correct a line or report a mistake](docs/languages.md)

<img src="docs/media/umbra.webp" alt="The player: Umbra nods beside the song and falls asleep on pause, and the line shows the shape of the whole song" width="100%">

| | |
| --- | --- |
| <img width="620" src="docs/media/extensions.webp" alt="The page with the extensions that come with umbrify, some of them switched on"> | <img width="230" src="docs/media/miniplayer.webp" alt="The miniplayer with the cover, the title and the controls"> |
| Extensions | Miniplayer |

## With a free account

umbrify has mostly been tried with Premium. One tester with a free account reported that songs of Spotify play on their PC.
That is all that is known so far. Files on your PC play without Premium in any case.

When an advertisement plays on your phone or in the Spotify app, umbrify shows it as one. It does not skip or mute any.

If something does not work with your free account, please
[report it](https://github.com/OxelDev/Umbrify/issues/new/choose).

## Install

The downloads for Windows, Linux and macOS are on the [releases page](https://github.com/OxelDev/Umbrify/releases).
At the first start you sign in with your Spotify account in the browser.

### Windows

- `umbrify-setup.exe` installs umbrify for your user. It needs no administrator rights, and `--quiet` installs
  without a window. Remove it in the settings of Windows like any other program. It asks whether your data should be deleted too, see
  [What umbrify keeps on your PC](#what-umbrify-keeps-on-your-pc).
- `umbrify-portable.zip` keeps its settings, its cache and your sign-in in its own folder. The sign-in only works for the
  same Windows user on the same PC. Anywhere else you sign in again.

The files are not signed, so Windows SmartScreen may warn before the first start. `SHA256SUMS.txt` beside them on the
releases page has the checksums. This shows yours in PowerShell: `Get-FileHash umbrify-setup.exe`.

### Linux

For x86-64 PCs. The files are built on Ubuntu 22.04 and need a system that is as new or newer.

- `umbrify-0.11.1-x86_64.AppImage` is one file: make it executable and start it.
- `umbrify-0.11.1-x86_64-linux.tar.gz` has an `install.sh`, which puts umbrify into `~/.local` and the menu of your
  desktop.

umbrify stores your sign-in encrypted. The key for it is in the keyring of the desktop, such as GNOME Keyring or KWallet.
Without a keyring you sign in again at each start.

### macOS

macOS 12 or newer, Intel and Apple silicon. Open `umbrify-0.11.1-universal-macos.dmg` and drag umbrify into Applications.

umbrify is not signed by Apple, so macOS blocks the first start. Allow it under System Settings > Privacy & Security with
"Open Anyway". Your sign-in is stored encrypted, with the key in the Keychain.

umbrify is new on Linux and macOS and has been tried much less there than on Windows.

## What it does not do

- Download music for listening offline.
- Show music videos. Where Spotify has the song without the video, it plays that.
- Update itself on macOS. It tells you about a new version, and you put it in place.
- On Linux and macOS: show moving covers or the miniplayer, or use a sound device exclusively.
- On macOS: stay in the menu bar when you close the window.

Spotify can change its service at any time. Parts of umbrify can then stop working until there is an update.

## What umbrify connects to

**Always**

- **Spotify:** `spotify.com`, `scdn.co`, `spotifycdn.com` and `spotify.link`, for signing in, music, pictures and everything
  on the pages. Spotify names the address of each song, podcast and picture, and umbrify loads it from there. Some of
  these servers belong to others, for example to the maker of a podcast.
- **GitHub:** `api.github.com`, `github.com` and `githubusercontent.com`, for new versions, at the start and once an
  hour. GitHub learns nothing about your Spotify account. You can switch this off in the settings.

- **LRCLIB and Genius:** `lrclib.net` gets the title, artist, album and length of a song that has no lyrics on Spotify. If it
  has none either, `genius.com` gets the title and the artist. You can switch both off in the settings under "Find missing
  lyrics".

**Only if you switch it on**

- **Lyrics word by word:** `lrclib.net` gets the same of every song that plays, and of the next one.
- **Translation on your PC:** the language is downloaded once from Mozilla's files at `storage.googleapis.com`. The lyrics
  stay on your PC.
- **Translation by an online service:** `api.mymemory.translated.net`, `api-free.deepl.com`, `api.deepl.com` or the
  LibreTranslate server that you enter gets the lines of the lyrics and the two languages, and your key if the service
  needs one.
- **Extensions of others:** only the servers that you allow for each extension.

umbrify has no server of its own and collects nothing about you. Spotify learns what you play, as from its own program.

If the Spotify program is installed, umbrify reads its fonts, so that the text looks the same. It only reads them. It
changes none of the files of that program.

## What umbrify keeps on your PC

On Windows everything is in one folder, `data`, beside the program: `%LOCALAPPDATA%\Programs\umbrify\data` after an
installation, and in the folder of a portable copy. Linux and macOS have places of their own for this:

| | Linux | macOS |
| --- | --- | --- |
| Settings, extensions, what Listening numbers counted | `~/.config/umbrify` | `~/Library/Application Support/umbrify` |
| Your sign-in (encrypted), languages for translations | `~/.local/share/umbrify` | `~/Library/Application Support/umbrify` |
| Songs and pictures it loaded, the last Home and library, the log, notes about a crash | `~/.cache/umbrify` | `~/Library/Caches/umbrify` |

In the settings, under Storage, you choose how much room the songs may take and where they are, and "Clear cache" empties
them, the pictures and the last Home. Signing out deletes the sign-in and the last Home.

Uninstalling on Windows asks whether your data should be deleted too. If you switch that on, nothing is left. Otherwise the settings, the
sign-in, the extensions and the listening numbers stay, and a new installation finds them again. The loaded songs and
pictures go either way, also from another place that you chose for them.

## Numbers

Measured on 1 January 2027 with umbrify 0.10.0 on Windows 11, Ryzen 5 5600 and Radeon RX 5600 XT: the portable copy on the
page to sign in, eight seconds after the start, medians of three starts.

| | |
| --- | ---: |
| From the start to the window | 549 ms |
| Memory in Task Manager | 27 MB |
| Private memory | 49 MB |
| Memory on the graphics card | 26 MB |
| Processor and graphics card while nothing moves | below 0.1 % |

Signed in and with music it needs more. That has not been measured yet.

In a test without a window, a playing song made umbrify draw 40 pictures in five seconds with the theme umbrify and 6 in the mode
Efficient.

## Something is wrong?

Open an [issue](https://github.com/OxelDev/Umbrify/issues/new/choose). The form says what is needed. Never attach
`session.json`: it holds your sign-in.

## Build it yourself

[CONTRIBUTING.md](CONTRIBUTING.md) has the steps for a change and for a release.

You need git, a C compiler and Rust 1.98 or newer, best from [rustup.rs](https://rustup.rs). What else is needed stands
below for each system: install that first. Then get the source, and run the other commands in its folder:

```text
git clone https://github.com/OxelDev/Umbrify
cd Umbrify
```

A program that is started from `target/release` does not look for updates.

### Build on Windows

The C compiler comes with the Visual Studio Build Tools ("Desktop development with C++"), or with MinGW-w64 and the
`x86_64-pc-windows-gnu` version of Rust.

```text
cargo build --release -p umbrify-app
```

The program is then `target\release\umbrify.exe`.

### Build on Linux

The names of the packages are those of Ubuntu 22.04, on which umbrify is built. The last two are needed to start
it: a Vulkan driver, if your graphics card has none yet, and the keyboard under X11.

```text
sudo apt-get install git build-essential curl pkg-config libssl-dev libasound2-dev libpulse-dev \
  libfontconfig1-dev libx11-dev libxcursor-dev libxi-dev libxrandr-dev libxcb1-dev libxkbcommon-dev \
  libwayland-dev mesa-vulkan-drivers libxkbcommon-x11-0
```

In the folder of the source:

```text
cargo build --release -p umbrify-app
target/release/umbrify
```

To have it in the menu of your desktop, make the archive and install from it:

```text
tools/release-linux.sh
cd target/dist
tar -xzf umbrify-*-linux.tar.gz
umbrify-*-linux/install.sh
```

With [appimagetool](https://github.com/AppImage/appimagetool) in the `PATH` the script also makes an AppImage.

### Build on macOS

git and the C compiler are in Apple's command line tools:

```text
xcode-select --install
```

In the folder of the source, this makes a disk image for the processor of your Mac and opens it:

```text
tools/release-macos.sh
open target/dist/umbrify-*-macos.dmg
```

For one image that runs on Intel and Apple silicon:

```text
rustup target add aarch64-apple-darwin x86_64-apple-darwin
tools/release-macos.sh --universal
```

## Rules and risks

- **Not official.** Spotify is a trademark of Spotify AB. The name is used here only to say which service the program works
  with. umbrify does not use the Spotify logo.
- **Spotify's terms.** Spotify's [terms of use](https://www.spotify.com/legal/end-user-agreement/) limit how its service may
  be used, and an unofficial client may break them. Spotify could limit or close an account because of it. You use umbrify
  at your own risk.
- **No piracy.** umbrify plays for the account that you sign in with. It has no download for offline listening, and does not
  skip or mute advertisements. Please do not ask for either.
- **Not for sale.** Part of the program may not be used commercially, see [License](#license).
- **The PlayPlay module** handles the keys that Spotify's music is encrypted with. Laws on this differ between countries.
  Check yours before you build, use or share umbrify.

None of this is legal advice.

## License

umbrify is open source under the [GNU General Public License, version 3 or later](LICENSE). It started from
code under that license, so umbrify has to keep it. One module holds data under [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/), which forbids commercial use.

| If you | then |
| --- | --- |
| use it or change it for yourself | you need not do anything |
| share it, changed or not | pass on the source under the same license, keep the notices, and say what you changed |
| publish a changed version | give it a name and an icon of its own: those of umbrify are not part of the license |
| want to sell it or use it commercially | you may not, as long as the PlayPlay module is in it |

It comes without any warranty. [NOTICE.md](NOTICE.md) has the exact words, with the additional permission that lets the GPL
and the module go together, and names the parts that others wrote. [THIRD_PARTY.md](THIRD_PARTY.md) has the licenses of
everything in the program.

## AI Disclosure

AI coding tools were used in developing and debugging umbrify. The translation of lyrics on your PC uses small
machine-learning models from Mozilla when you turn it on.
