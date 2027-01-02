# Changelog

What umbrify changed in the code that it started from. `NOTICE.md` names that code and its license.

## 0.11.1, 2027-01-02

### Fixed

- Updates are found again. The GitHub account is called OxelDev now, and they are looked up by the number of the repository, which stays the same when a name changes. Older versions do not accept files from the new name.

### Changed

- Windows names Oxel as the publisher.

## 0.11.0, 2027-01-01

### Added

- Songs for which neither Spotify nor LRCLIB has lyrics get their words from Genius. *Find missing lyrics* switches both off.
- *Time the lines* in the lower corner of lyrics without times: tap or press Space when a line begins, and the lyrics follow
  the song from then on. The times stay on this computer.
- The short clips of an album, an artist or a playlist have a button for their sound, and the key M. Music that plays is
  paused for it, and the sound is off again when the music goes on.
- *Blend* in the *Create* menu copies a link that a friend opens to start a Blend.
- *Leave playlist* in the menu of a playlist that somebody else shared with you.
- The page of an album shows similar albums.

### Fixed

- Audiobooks that have to be bought show a lock and say so. Before, their play button did nothing.
- Jams of people nearby are found again. The service sends their invitation in another form than before.
- *More by* on the page of an album stays in one row. Before, a last card could stand alone in a second one.
- Linux: two tests of the player no longer fail because of a token that a test before them left behind.

## 2027-01-01

### Changed

- Videos and everything else that moves stand still while the window is covered or minimised.
- A new version goes in by itself after ten minutes in the tray or minimised, if nothing plays. Before, it waited for the
  next start or a click.
- Windows: everything umbrify keeps is in one folder, `data`, beside the program, as in a portable copy. Before, it was spread
  over two hidden folders. Uninstalling asks whether it should be deleted too, and `--uninstall --quiet` keeps it.
- Windows: installing and removing have a window of their own, in the theme and the language of umbrify. It asks before
  anything is installed, fits itself to every size, and Umbra rises out of his lines while it works. Before, the
  installer did its work unseen. `umbrify-setup.exe --quiet` still does.
- The Themes and the Extensions page share one grid: the same edges, rows of 48 and steps of 8, 16 and 24.
- Hints on the Themes page have a fixed height, so that nothing below them moves.
- The program, its crates, folders, settings and font names are called umbrify. It has settings
  and a sign-in of its own.
- A new icon in violet with Umbra, a cat, in the place of the ghost Grave: in the window, on the play button, beside the
  clock and in the installer. The theme umbrify is violet too, its scheme Moss stays green.
- The link to a Patreon page is gone from the settings and from About.
- The Spotify logo is no longer offered as the icon of the program. Who had chosen it gets the icon of umbrify.
- A release is only made from the newest commit of `main`, and only after `tools/tests.py` ran every test on it without a
  failure. `CONTRIBUTING.md` has the steps, and `.github/rulesets` the rules for the repository.
- New pictures in the README, made by `tools/readme-media.py`, and a section about rules and risks.
- The scroll bar beside the lyrics stands at the edge of the window and begins below the buttons.
- The tests of `umbrify-lab` are one program instead of 65, which takes much less time and room to build.
- GitHub runs the tests for every pull request, also when only texts changed. It no longer opens requests for new versions
  of dependencies by itself.

### Security

- Linux and macOS: the lock files and the socket for a second start are in a folder that only the user can enter. Without
  `XDG_RUNTIME_DIR` they lay under known names in the shared `/tmp`, where another user of the computer could put
  something in their place, keep umbrify from starting, or receive what was handed over. Links are not followed.
- What arrives at that socket is read up to 64 KB, not without an end.
- Updates are only accepted with the key of umbrify.
- `zip` 4 -> 9 and `zbus` 5.19.1 -> 5.19.3, with `zvariant` 5.15.3, for the known faults in the older ones. The functions of
  `zip` with faults were not in use.
- The actions on GitHub are pinned to commits, and the dependencies are checked for known faults every week.

### Added

- Extension "Volume limit": the volume never goes above a chosen level.
- Extension "List overview": length, artists, albums and more of a whole playlist, album or Liked Songs, and its songs as
  CSV or text to copy.
- Extension "Look up on the web": a song, an album or an artist on YouTube, Genius, Last.fm, MusicBrainz, Discogs and
  Wikipedia.
- Skip rules for covers and tributes, demos, intros and interludes, and songs longer than ten minutes.
- Interface modes on the Themes page, for every theme: Compact, Liquid Glass, Deck and Efficient. In Liquid
  Glass the player floats over the panels: pages and lists pass below it, bend at its edges with the curve of
  liquid-rust, dissolve towards its lower edge, and end above it. Menus, windows, the search field and buttons are glass
  too. A button swells when it is pressed, the edges split the light into its colors, and that light follows the
  pointer. Text on it stays readable over a white or a black picture. In Deck the library and the panel of the song
  change sides, and the player is on top. Efficient saves power: no backdrop, no movement and no Canvas.
- Designs for the player: Island, Slim and Large, and a choice of what it shows.
- Styles for lyrics: Flowing, Spotlight and Poster.
- The cover of the song turns after the pointer like a card in the hand, in the Now Playing view and beside the lyrics.
- The buttons above the lyrics leave when the pointer rests while a song plays, in full screen with the player, and come
  back when it moves.
- "Find missing lyrics": LRCLIB is asked for songs without lyrics on Spotify, also when Spotify refuses them, again when
  it is busy, and with simpler names. On from the start, with a switch in the settings.
- Extensions "Volume with the wheel", "Quieter at night", "Jump back and forward", "What you played last", "Clock in the player",
  "Clean titles", "Hide promotions" and "Game mode", icons for all extensions, and a list of those known from Spicetify.
- A skip rule for music videos.
- The installer can put an icon on the desktop. Who deletes it does not get it back with an update.
- One theme by day and another by night.
- The theme editor makes a whole palette from one color or from the playing cover, has ready layouts, "Surprise me", and
  Undo and Redo.
- Themes Deep Sea, Sunset, Blossom, Espresso and Phosphor.
- Themes Solarized, Everforest, Kanagawa, Neon Dusk and Clear Sight, which has the strongest contrast.
