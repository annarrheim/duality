# Duality

Pick images from disk and use them as a light/dark wallpaper that follows the GNOME system style.

> **Work in progress.** Duality is being built step by step. See [`docs/project-plan.md`](docs/project-plan.md) for the plan, decisions and progress, [`docs/project-brief.md`](docs/project-brief.md) for the background, and [`docs/screenshots/`](docs/screenshots/) for mockups.

## Requirements

- Ubuntu 26.10 (GNOME Shell 51) or newer
- Rust stable (installed via [rustup](https://rustup.rs); `rust-toolchain.toml` selects it)
- System build dependencies:

  ```sh
  sudo apt install build-essential pkg-config libgtk-4-dev libadwaita-1-dev
  ```

## Building

```sh
cargo build
cargo test
```

## License

Duality is free software, released under the [GNU General Public License v3.0 or later](LICENSE).
