# Working on umbrify

Nothing is released without passed tests.

## A change

1. Make a branch: `git switch -c fix/short-name`.
2. Change the code and add a test for it. Add a line to [CHANGELOG.md](CHANGELOG.md), newest first.
3. Try it on your PC:

   ```text
   cargo run -p umbrify-app
   cargo clippy --workspace --exclude rustify-core --exclude rustify-player --exclude rustify-audio --all-targets --no-deps --locked -- -D warnings
   python tools/tests.py
   ```

   The last one runs every test, several at the same time and without a sound. `--only themes` runs a part of them. The tests
   of `umbrify-lab` are one program: a new file in `crates/umbrify-lab/tests` also needs its line in `tests/all.rs`.
4. Commit as `type: short summary`, for example `fix: keep the queue after a restart`. Push the branch and open a pull
   request.
5. GitHub tests a pull request on Windows, Linux and macOS. Merge when "All tests passed" is green. Never skip or weaken a test to get
   there.

A new text in the program also needs its line in `crates/umbrify-ui/src/words/turkish.rs`. [Other languages](docs/languages.md),
[themes](docs/themes.md), [extensions](docs/extensions.md) and [how the parts fit together](docs/architecture.md) have pages
of their own.

## A release

1. Raise `version` in `Cargo.toml`, with `docs/releases/<version>.md` for what is new.
2. Commit it on `main`, push it, and run `python tools/tests.py` without other changes in the folder.
3. Run `pwsh -File tools/publish.ps1 stable`, or `nightly`. It needs PowerShell 7 and the release key. GitHub builds the
   setup, the portable copy and the files for Linux and macOS, and starts each of them once.
4. Read `NOTES.md` and run the commands that the script names at the end. Only they publish something.

The script refuses every other commit than the newest one of `main`, and one that has not passed all tests on this PC. On
Linux and macOS a release is only built and started, unless you run the tests there: `gh workflow run ci.yml`.
[More about updates and the key](docs/updates.md)

## The rules of the repository

They are in `.github/rulesets`. Whoever owns the repository switches them on once:

```text
gh api -X POST repos/OxelDev/Umbrify/rulesets --input .github/rulesets/main.json
gh api -X POST repos/OxelDev/Umbrify/rulesets --input .github/rulesets/versions.json
```

GitHub offers them for public repositories, and for private ones with a paid plan.

## What is not taken

Downloads for offline listening, skipping or muting advertisements, getting around limits of an account, the Spotify logo,
and keys, tokens or passwords in the source. See [Rules and risks](README.md#rules-and-risks).
