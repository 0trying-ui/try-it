# Aero

A small web browser for Windows that uses as little memory as it can.

![Aero with nothing open: one search bar and a row of tabs](docs/images/block.png)

When nothing is open, Aero is one search bar with your tabs below it. Open a page and it grows into a window with a single row on top.

![Aero showing Wikipedia, with Claude's panel on the right](docs/images/page-and-claude.png)

## Download

**[Download AeroSetup.exe](https://github.com/0trying-ui/try-it/releases/latest)** and open it.

- It installs for you only and needs no admin rights.
- Windows may warn about an unknown publisher, because Aero isn't signed yet. Click **More info**, then **Run anyway**.
- From then on Aero updates itself: it downloads a new version in the background and puts it in place when you close it.
- Windows 11 has everything Aero needs. Windows 10 may need Microsoft's free [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

## Why it's small

Chrome and Firefox each bring their own browser engine, about 500 MB on disk. Aero uses the one that already comes with Windows, so the whole app is a 9 MB file. It also gives memory it isn't using back to Windows, and puts tabs you aren't looking at to sleep.

Memory in use, counting all of the engine's helper programs, measured on one PC in December 2026:

| | Aero | Chrome |
|---|---|---|
| Wikipedia | about 115 MB | 226 MB |
| Nothing open | under 10 MB | 191 MB (its new tab) |

Your numbers will differ: the same page varied by up to 30 MB between runs.

## What it does

- Search or type an address. Aero finishes the names of sites you've been to.
- Blocks ads, trackers and cookie banners.
- Saves passwords, locked to your Windows account, with Windows Hello before you can see them.
- Adds extensions from the Chrome Web Store, and shows Claude's extension in a panel beside the page.
- Drag a tab out to give it its own window.
- Your own picture behind the search bar, if you like.

## Build it yourself

You need Rust and Microsoft's C++ build tools.

```
cargo run -p aero-app            # Aero, with last time's tabs
cargo run -p aero-app -- --demo  # four sample tabs, nothing saved
cargo test --workspace
```

The window is drawn with [egui](https://github.com/emilk/egui); pages are shown by WebView2. [CLAUDE.md](CLAUDE.md) describes how everything fits together.

## Licence

MIT, see [LICENSE](LICENSE). The Inter font has its own licence: `crates/aero-app/assets/fonts/OFL.txt`.
