<p align="center">
  <img src="website/public/logo.svg" width="96" alt="strata logo">
</p>

<h1 align="center">strata</h1>

<p align="center">A fast, extensible terminal file explorer written in Rust.</p>

![strata](website/public/media/overview.gif)

Panels, previews, git, undo, disk usage, Docker and remote servers behind a few keys. Runs on Linux, macOS and Windows.

**[Documentation](https://hilthontt.github.io/strata/docs/)** · [Quick start](https://hilthontt.github.io/strata/docs/quick-start/) · [Key bindings](https://hilthontt.github.io/strata/docs/keybindings/) · [Plugins](https://hilthontt.github.io/strata/docs/plugins/)

| Dashboard | Disk usage |
| --- | --- |
| ![Disk space, I/O and memory pressure](website/public/media/dashboard.png) | ![Folders listed by size](website/public/media/usage.png) |
| **Git menu** | **Thumbnail grid** |
| ![Diff, stage, commit, log and blame](website/public/media/git.png) | ![A folder of pictures as tiles](website/public/media/grid.png) |

## Demo

<p align="center">
  <a href="https://www.youtube.com/watch?v=jjrBXOxDv3o">
    <img src="https://img.youtube.com/vi/jjrBXOxDv3o/hqdefault.jpg" width="480" alt="Watch the strata demo on YouTube">
  </a>
  <br>
  <em>▶ Watch the demo on YouTube</em>
</p>

## Features

**Browse**

- Up to six panels side by side, tabs, a tree view (`z t`) and a thumbnail grid for photos and videos (`z g`)
- Previews of code, Markdown, images, PDFs, video, office documents, CSV, JSON/YAML/TOML, SQLite, archives and binaries
- History per panel (`H` / `L`), a jump list of frequent folders (`g j`), pins, colour tags (`,`), and saved layouts and sessions
- Folder sizes in the list (`d c`), and git-ignored files hidden on request (`z i`)

**Work with files**

- Copy, move, rename, trash, link, `chmod` and `chown`, with undo and redo; name clashes are settled one by one
- Bulk rename in `$EDITOR` or with a pattern (`photo-{n:3}{.ext}`, `s/old/new/`) and a live preview
- Background jobs with speed and time left; pause them, cap their bandwidth, resume failed ones, or retry as root
- Browse zip and tar archives like folders, extract and create them, including password-protected zips
- Sync folders (`:sync`), find duplicates (`:dupes`), compare files and folders (`C`), and verify checksums (`#`)

**Find things**

- Filter by fuzzy match, glob or regex (`/`), fuzzy-find below a folder (`f`), and search contents with ripgrep (`ctrl+g`)
- Go to an item as you type its name (`-`, then `]` / `[`), and list every file changed in git (`g m`)
- `:find` by name, size, age, type or tag, with the results listed in the panel to work on

**Beyond the local disk**

- SFTP, S3, WebDAV, FTP and any [rclone](https://rclone.org) remote in the panels, and SMB and NFS mounts, with passwords in the system keychain
- Docker containers: start, stop, inspect, read logs and browse their filesystems
- A dashboard for disks, I/O and memory pressure, an ncdu-style disk usage view, and safe ejecting of USB drives

**Make it yours**

- 28 themes, vim or classic (`ctrl+c` / `ctrl+v`) keys, all remappable, and full mouse support
- Lua plugins that add keys, commands, panels, previews, columns and sort orders, or refuse operations
- Scriptable: `:` commands at startup (`-e`) or sent to a running instance (`--remote`), and a file picker for editors (`--chooser-file`)

## Install

Download the archive for your system from the [latest release](https://github.com/HilthonTT/strata/releases/latest), unpack it and put `strata` in a folder on your `PATH`:

| System | File |
| --- | --- |
| Linux | `…-x86_64-unknown-linux-gnu.tar.gz`, or `aarch64` for ARM64 |
| macOS | `…-aarch64-apple-darwin.tar.gz` for Apple Silicon, `x86_64` for Intel |
| Windows | `…-x86_64-pc-windows-msvc.zip` |

The binaries are not signed, so macOS and Windows warn about them the first time. The [installation guide](https://hilthontt.github.io/strata/docs/installation/) shows how to check a download and open it.

To build it from source instead:

```sh
git clone https://github.com/HilthonTT/strata && cd strata
make install            # installs to ~/.local/bin
```

Or install with Cargo: `cargo install --locked --git https://github.com/HilthonTT/strata strata`.

Not available yet: a Homebrew formula, an AUR package and crates.io. The recipes are in [`packaging/`](packaging) and [`flake.nix`](flake.nix).

`make install` also installs the man page (`man strata`); with Cargo, run `strata --man > ~/.local/share/man/man1/strata.1`.

Building needs Rust 1.95 or newer. On Linux and macOS you also need OpenSSL headers for SFTP (`libssl-dev` on Debian/Ubuntu). S3, WebDAV, FTP and rclone connections need the [`rclone`](https://rclone.org/install/) command. Icons need a [Nerd Font](https://www.nerdfonts.com); set `icons = false` if you don't use one.

## Usage

```sh
strata [DIR...]           # one panel per directory
```

| Key | Action | Key | Action |
| --- | --- | --- | --- |
| `h j k l` | navigate | `space` / `v` | mark / visual select |
| `y y` `x` `p` | copy, cut, paste | `c` / `m` | copy / move to the next panel |
| `d d` / `D` | trash / delete | `r` / `R` | rename / bulk rename |
| `a` / `A` | new file / directory | `/` / `f` | filter / fuzzy find |
| `tab` / `n` | next / new panel | `1`–`5` | files, dashboard, Docker, NAS, disk usage |
| `H` / `L` | back / forward | `g o` | pick from the panel's history |
| `T` | theme picker | `:` | command palette |
| `u` / `ctrl+r` | undo / redo | `ctrl+g` | search file contents |
| `alt+j` / `alt+k` | scroll the preview | `alt+/` | search the preview |
| `t` | new tab | `g t` | next tab |
| `s` | sort menu | `E` | open the directory in your editor |
| `Y` / `=` | duplicate / permissions | `C` / `#` | compare / checksums |
| `U` | browse the trash | `g l` | paste as symlink |
| `d c` | folder sizes | `X` | extract the archive |
| `alt+p` | pause / resume the latest job | `alt+R` | resume a failed copy |
| `y d` | copy the current directory's path | `Q` | quit and `cd` your shell there |
| `alt+s` | retry a refused operation as root | `:each` | run a command per marked item |
| `g r` | rename with a pattern | `,` | tag menu |
| `g s` | find by size, age, type, tag | `g a` | flatten / back |
| `g S` | git status panel | `5` | disk usage |
| `z t` | tree view / back | `;` | git menu |
| `z g` | thumbnail grid / list | `h j k l` | move across the grid |
| `-` | go to an item by name | `]` / `[` | next / previous match |
| `v` / `V` | mark / unmark a range | `{` / `}` | move the tab left / right |
| `y n` / `y s` | copy the name / without extension | `y u` | forget what was copied or cut |
| `g m` | files changed in git | `:changes` | the same, as a command |
| `z i` | hide / show git-ignored files | `.` | hide / show dotfiles |
| `g j` | jump to a frequent folder | `:z <words>` | jump to the best match |
| `?` | all keys | `q` | quit |

Run `:` commands at startup with `-e`, or send them to a running strata (Unix) from scripts and editors:

```sh
strata -e 'select *.jpg' ~/Pictures          # run commands as it starts
strata --remote 'cd ~/projects'              # drive the running instance
strata --remote-query | jq -r '.marked[]'    # read its marked items
strata --list-instances                      # several running? pick one with --instance <pid>
```

Prefer superfile's keys (`ctrl+c`, `ctrl+x`, `ctrl+v`, `ctrl+d`…)? Set `keymap = "default"` under `[general]`.

To let `Q` change your shell's directory, add the wrapper to your shell config:

```sh
eval "$(strata --shell-init bash)"     # ~/.bashrc  (zsh: --shell-init zsh in ~/.zshrc)
strata --shell-init fish | source       # ~/.config/fish/config.fish
Invoke-Expression (& strata --shell-init powershell | Out-String)   # $PROFILE
```

## Configuration

Run `strata --dump-config > ~/.config/strata/config.toml` to start from a documented config. In it you can set the theme and key preset, remap keys, choose programs per file type (`[open_with]`), enable plugins and add NAS connections. To make a custom theme, add a `.toml` file in `~/.config/strata/themes/`.

## Plugins

Plugins are Lua files in `~/.config/strata/plugins/`. strata ships official ones: `git`, `bookmarks`, `archive` (previews of `.7z` and `.rar` archives), `zoxide` and `protect` (refuses to delete, move, rename or overwrite items tagged `keep`; off by default). See [docs/plugins.md](docs/plugins.md) for the API.

Install plugins from git repositories, and keep `~/.config/strata/plugins.toml` with your dotfiles to get the same ones, at the same commits, elsewhere:

```sh
strata plugin add someone/strata-foo --ref v1.2   # also: list, update, remove, install
```

## Documentation

The docs are at [hilthontt.github.io/strata](https://hilthontt.github.io/strata/docs/). Their source is in [`website/`](website), a Next.js site deployed to GitHub Pages. Run `make website-dev` to preview it locally.

## Development

```sh
make check    # fmt, clippy, tests (what CI runs)
make run
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the setup, how the code is laid out and what a pull request needs. The code is a Cargo workspace:

| Crate | Purpose |
| --- | --- |
| `strata-core` | filesystem backends (local, SFTP, Docker, archives, rclone), file operations, undo, jobs, search, git, NAS, keychain |
| `strata-sys` | disks, I/O, memory pressure, disk usage, Docker CLI |
| `strata-config` | config file, keymap, themes |
| `strata-plugin` | Lua plugin host |
| `strata` | the TUI |
| `xtask` | dev tasks: `cargo xtask media` records the docs screenshots and GIFs, `cargo xtask social` draws the social preview |

## License

MIT
