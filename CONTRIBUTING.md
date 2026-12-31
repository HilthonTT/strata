# Contributing to strata

Bug reports, fixes, features, themes, plugins and documentation are all welcome.

## Reporting bugs and suggesting features

Open an [issue](https://github.com/HilthonTT/strata/issues). For a bug, include:

- what you did, what you expected and what happened instead
- your OS, terminal and `strata --version`
- the parts of your `config.toml` that matter, and whether it still happens with `[plugins] enabled = []`

For a larger feature, open an issue before you write the code, so we can agree on how it should work.

## Setting up

You need Rust 1.95 or newer and, on Linux and macOS, the OpenSSL headers (`libssl-dev` on Debian and Ubuntu).

```sh
git clone https://github.com/HilthonTT/strata && cd strata
make run ARGS="~/Pictures"   # run a debug build
make check                   # formatting, clippy and tests
```

`make help` lists the other tasks.

## How the code is laid out

| Path | What is in it |
| --- | --- |
| `crates/strata-core` | Filesystem backends, file operations, undo, jobs, search, git. No UI. |
| `crates/strata-sys` | Disks, I/O, memory, disk usage, Docker |
| `crates/strata-config` | The config file, key maps and themes |
| `crates/strata-plugin` | The Lua plugin host |
| `crates/strata` | The TUI |
| `plugins` | The official Lua plugins |
| `website` | The website and the docs |
| `xtask` | Records the screenshots and draws the social preview |

Inside `crates/strata/src`, `ui/` draws the screen and `app/` holds the state and behaviour:

| Module | What is in it |
| --- | --- |
| `app/browse` | Panels, tabs, the sidebar, finding, jumping, sessions and layouts |
| `app/files` | File operations, archives, sync, renaming, undo |
| `app/input` | Keys, mouse, prompts and pickers, actions and `:` commands |
| `app/preview` | One module per kind of preview, and the thumbnails |
| `app/system` | Background workers, external programs, plugins, git, the other views |

Most of these modules add an `impl App` block, so a feature's state and behaviour stay together.

### Adding an action

1. Declare it in the `actions!` list in `crates/strata-config/src/keymap.rs`, and put it under a heading in `Action::section`.
2. Bind it in the `VIM` and `STANDARD` presets, or in `COMMON` for both. `STANDARD` has no multi-key sequences. A test checks that the presets leave the official plugins their keys.
3. Handle it in `App::dispatch` in `crates/strata/src/app/input/actions.rs`.
4. Add it to `website/app/docs/keybindings/page.mdx`.

### Things to keep in mind

- **Never block the UI thread.** Remote filesystems, git and anything that reads many files run on a worker and report back through an `AppEvent`.
- **Don't lose data.** Nothing is overwritten without asking, and what can be undone goes into the undo history.
- **Go through `Vfs`.** A panel can show an SFTP server, a container or an archive. Check `vfs.is_local()` before you use `std::fs`.
- **Keep it portable.** CI runs the tests on Linux, macOS and Windows.

## Tests

Fix a bug together with a test that fails without the fix. Tests of the whole app start from `test_app` in `crates/strata/src/app/testing.rs`; use `tempfile` for files.

CI also builds without the optional features: `cargo check -p strata --no-default-features`.

## Commits and pull requests

- Write commit messages as [Conventional Commits](https://www.conventionalcommits.org), as the history does: `fix(core): prevent data loss in moves`.
- Keep a pull request to one topic, and refactoring apart from changes in behaviour.
- Run `make check` before you push.
- Update the README and the docs in `website/` when users will notice the change. Preview them with `make website-dev`.
- If the TUI looks different, `make media` records the screenshots again (it needs `tmux`).

## Plugins and themes

You can share a plugin from your own git repository, without changing strata: see [docs/plugins.md](docs/plugins.md). New official plugins and built-in themes are welcome as pull requests.

## License

strata is released under the [MIT license](LICENSE), and so are contributions to it.
