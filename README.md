<p align="center">
  <img src="assets/imo/mobile.webp" width="42%" alt="IMO Studio mobile logo with the creator holding a phone">
  <img src="assets/imo/repository.webp" width="42%" alt="Crowned creator with a blue flame">
</p>

<h1 align="center">IMO Studio</h1>
<p align="center">An alternative RuStudio modified for low-end phones and laptops. Unofficial RuStudio fork. Created by @imnotnathan99 on TikTok.</p>

## What changed from RuStudio

Modified in December 2026:

- Tuned to run better on phones, with less lag and fewer crashes
- New UI, name and logo
- Some features changed or removed

## Before you use it

- IMO Studio is **not made, approved or supported by Roblox**.
- It works with Roblox files and services. This may go against Roblox’s Terms of Use. Use it at your own risk.
- Signing in with your Roblox account can put that account at risk. Never share your password or cookie with anyone.
- Back up your places before you open or edit them.

## [Download Build 24 preview](https://github.com/imnotnathan99-dev/IMO-Studio/releases/tag/build-24)

**Back up your projects first.** These APKs have separate debug signatures and may fail to update an existing installation. Uninstalling can erase local data.

| Device | Download |
| --- | --- |
| Most Android phones | [ARM64 APK](https://github.com/imnotnathan99-dev/IMO-Studio/releases/download/build-24/IMO-Studio-arm64-v8a.apk) |
| 32-bit ARM Android | [ARMv7 APK](https://github.com/imnotnathan99-dev/IMO-Studio/releases/download/build-24/IMO-Studio-armeabi-v7a.apk) |
| Intel/AMD Android | [x86-64 APK](https://github.com/imnotnathan99-dev/IMO-Studio/releases/download/build-24/IMO-Studio-x86_64.apk) |
| Windows x64 | [Windows ZIP](https://github.com/imnotnathan99-dev/IMO-Studio/releases/download/build-24/IMO-Studio-Windows-x64.zip) |
| Linux x86-64 | [Linux archive](https://github.com/imnotnathan99-dev/IMO-Studio/releases/download/build-24/IMO-Studio-Linux-x86_64.tar.gz) |

[Verify Build 24 downloads](https://github.com/imnotnathan99-dev/IMO-Studio/releases/download/build-24/SHA256SUMS.txt)

### Mobile update preview

The Actions workflow builds Windows x64, Linux x86-64, Android ARM64, ARMv7 (32-bit ARM) and x86-64. Android requires Android 9 or newer and compatible graphics. Choose a package for your OS architecture. Test signatures may differ from your installed app. Keep your projects backed up. The older Build 23 downloads below do not include this preview.

- In Settings, choose Font Pack to switch between Builder Sans and Minecraft.
- Copy All and Cut All act on the whole script. Paste uses the caret or selection. Undo restores edits.
- In touch Explorer, turn on Multi Select to toggle objects, then copy or cut. Turn it off and select a destination before pasting into it.
- For a personal mobile MCP server, follow the [Cloudflare setup](tools/mcp-worker/README.md).

## Download Build 23

[Open all downloads on GitHub Releases](https://github.com/imnotnathan99-dev/IMO-Studio/releases/tag/build-23)

| Device | Download | Installation |
| --- | --- | --- |
| Android 9+ · ARM64 | [APK](packages/IMO-Studio-23.apk) | Open the APK and select **Mobile** during setup. |
| Windows · x64 | [Windows ZIP](packages/IMO-Studio-Windows-x64.zip) | Extract the ZIP, then run `install.cmd` or launch `rustudio.exe` directly. |
| Linux · x86-64 | [Linux archive](packages/IMO-Studio-Linux-x86_64.tar.gz) | Extract the archive and run `sh install.sh` in the extracted folder. Launch with `~/.local/bin/imo-studio`. |

[Verify downloads with SHA-256](packages/SHA256SUMS.txt). The Android APK is a debug-signed test build. Back up your projects before updating. Desktop installs have separate shortcuts but may share settings and local data with RuStudio.

## On your phone

- **Home** opens a new place, local files, Roblox place IDs and performance controls.
- **Panels** opens Explorer, Properties, Toolbox and the assistant. **Tools** holds extra editing controls.
- **Lite** lowers 3D resolution to 33% with a 30 FPS limit. **Balanced** adjusts detail automatically. **Quality** favors sharper graphics.
- **Forma** can share a model with the Android app.
- **AI** can inspect isolated parts with `observer_view`. Play and Run remain manual. Only connect trusted clients. The Android MCP feature uses RuStudio’s shared relay, which carries tool requests, responses and previews.

## Build from source

Use a stable Rust toolchain with Cargo. On Ubuntu install `pkg-config libasound2-dev libudev-dev build-essential`. On Windows use the MSVC toolchain with Visual Studio C++ build tools and the Windows SDK. Double-click `Build-and-install-Windows.cmd` in the extracted source directory to compile and install locally, or build manually. Run `cargo build --release --locked -p rustudio --bin rustudio`. The desktop binary keeps its upstream filename. See [Android build instructions](IMO-STUDIO.md) and [upstream documentation](UPSTREAM.md).

## Credits

Based on [RuStudio 0.11.4](https://github.com/rustudio-org/rustudio/tree/edff2965812f9c97f8db61b45a2502b0b9cebfc1). Independent project, unaffiliated with Roblox Corporation or the upstream developers. See [GPL-3.0-only](LICENSE), [credits](CREDITS.md) and [font notes](assets/imo/README.txt). Third-party assets retain their respective rights.
