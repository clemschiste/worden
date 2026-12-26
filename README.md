# worden

**worden** is a terminal vocabulary trainer for Dutch, built as a TUI with
[Ratatui](https://ratatui.rs) and backed by a local SQLite database.

Add words with their grammatical details, then practise them through short
challenges right in your terminal. Progress is stored locally between sessions.

## Features

- Add **nouns** (`de` / `het` gender and plural), **verbs** (past participle and
  `zijn` / `hebben` auxiliary) and **adjectives** (comparative and superlative).
- Manage **languages**: Dutch (`nl`) is seeded as the studied language, and you
  can add translation languages (for example `fr` / `en`) from the TUI. Each
  role has a **default language** (shown top-right in the header and marked
  `★ default` in the Languages list) used when adding new words; select a
  language and press `Enter` to change the default. Each word is linked to a
  translation in the language of your choice.
- Practise with three challenge kinds:
  - **Article** — choose the right article (`de` / `het`) for a noun;
  - **Translate** — translate a word;
  - **Past participle** — give the past participle of a verb.
- Per-word progress tracking in SQLite (attempts, correct answers, timestamps).
- Editable dictionary: list all words, filter them with a live search bar,
  edit a word or delete it (with confirmation).
- Keyboard-driven interface with a help overlay.
- Stats section is a placeholder for now and will grow over time.

## Installation

### Prebuilt binaries

Download the binary for your platform from the
[Releases](https://github.com/clemschiste/worden/releases) page:

| Platform | Asset |
| --- | --- |
| Linux (x86_64) | `worden-linux-x86_64` |
| Windows (x86_64) | `worden-windows-x86_64.exe` |
| macOS (Apple Silicon) | `worden-macos-arm64` |

On Linux and macOS, make the downloaded file executable before running it:

```bash
chmod +x worden-linux-x86_64   # or worden-macos-arm64
./worden-linux-x86_64
```

### From source

You need a recent stable [Rust](https://www.rust-lang.org/tools/install)
toolchain (edition 2024). The SQLx queries are checked offline, so enable
`SQLX_OFFLINE`:

```bash
SQLX_OFFLINE=true cargo build --release
./target/release/worden
```

The repository also ships a [just](https://just.systems) file:

```bash
just start   # run in development mode
just test    # run the test suite
just prep    # update the SQLx offline query cache
just migrate # apply migrations to the local database
```

## Usage

Run the binary:

```bash
worden
```

On first launch, the application creates its data directory, the SQLite
database `worden.db` and applies the bundled migrations automatically. The
database lives in the OS-specific user data directory:

| Platform | Location |
| --- | --- |
| Linux | `~/.local/share/worden/worden.db` |
| macOS | `~/Library/Application Support/worden/worden.db` |
| Windows | `%APPDATA%\worden\data\worden.db` |

### Keyboard shortcuts

Global:

| Key | Action |
| --- | --- |
| `F1` | Open / close help |
| `Tab` / `Shift+Tab` | Next / previous section |
| `Esc` | Focus the sidebar |
| `1` – `5` | Jump to a section (sidebar) |
| `q` | Quit from sidebar, Words or Stats |
| `Ctrl+C` | Always quit |

Sidebar:

| Key | Action |
| --- | --- |
| `↑` / `↓` / `←` / `→` | Move between sections |
| `Enter` | Open the selected section |

Add word:

| Key | Action |
| --- | --- |
| `↑` / `↓` | Move between fields |
| `←` / `→` | Change a selector |
| `Enter` | Confirm selector / submit the word |

New words use the default studied and translation languages selected in the
Languages section (displayed in the header). Language selectors are only
shown when editing an existing word.

Words (dictionary):

| Key | Action |
| --- | --- |
| `/` | Focus the search bar (filters live) |
| `↑` / `↓` | Move between words (also while searching) |
| `Enter` | Edit the selected word |
| `d` / `Delete` | Delete the selected word (then `y` / `n`) |
| `Esc` | Clear the search / cancel edit / focus the sidebar |

While editing:

| Key | Action |
| --- | --- |
| `↑` / `↓` | Move between fields |
| `←` / `→` | Change a selector |
| `Enter` | Save the word |
| `Esc` | Cancel |

Languages:

| Key | Action |
| --- | --- |
| `a` | Open the add-language form |
| `↑` / `↓` | Select a language / move between fields |
| `Enter` | Set the selected language as default for its role / add language |
| `←` / `→` | Change role (Studied / Translation) |
| `Esc` | Cancel add form / focus the sidebar |

Challenge:

| Key | Action |
| --- | --- |
| `Enter` | Send answer |
| `↑` / `↓` | Change challenge kind |
| `←` / `→` | New challenge |

## Development

Project layout:

```text
src/
  main.rs        entry point, channels and core loop spawn
  tui.rs         terminal UI, input handling and rendering
  config.rs        configuration and SQLite connection / migrations
  core/          application core and commands
  words/         word listing, creation, edition, deletion and progression
  challenges/    challenge generation and validation
migrations/      SQLx migrations (embedded into the binary)
.sqlx/           offline SQLx query cache
```

## License

Licensed under either of the following, at your option:

- MIT license ([LICENSE-MIT](LICENSE-MIT))
- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
