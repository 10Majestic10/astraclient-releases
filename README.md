# Astra Client

**An open-source launcher for Minecraft: Java Edition, built in Rust for Windows 10 and 11 (64-bit).**

Keep a vanilla survival world, a heavily modded pack, and a PvP setup side by side. Each instance has its own game version, mods, worlds, and settings, so you can switch between them without moving files around.

[Download the latest release](https://github.com/10Majestic10/astraclient-releases/releases/latest) · [Explore the code](#under-the-hood) · [Build your own client](#build-your-own-client)

## What you can do

| Feature | How it works |
| --- | --- |
| **Manage instances** | Start with vanilla Minecraft, Fabric, Quilt, Forge, or NeoForge. Import Modrinth packs (`.mrpack`), Prism Launcher, MultiMC, and CurseForge exports. |
| **Find and update mods** | Browse Modrinth for mods, resource packs, shaders, and data packs. Astra checks compatibility and helps you install dependencies. |
| **Customize your look** | Preview skins and animated capes in 3D, filter the cape collection, and save your favorites. |
| **Adjust the game view** | With Astra Visuals, move HUD elements, customize your crosshair, zoom in, or add effects like northern lights and fireflies. |
| **Recognize other Astra players** | See a ✦ Astra label in name tags and the player list. You can turn off your own visibility in the launcher's Capes settings. |

Some features require a compatible Minecraft version and the corresponding Astra mod. Check the [release notes](https://github.com/10Majestic10/astraclient-releases/releases) for what's included in your download.

## Get started

1. Download the Windows ZIP from [GitHub Releases](https://github.com/10Majestic10/astraclient-releases/releases/latest) and extract it to a folder you want to keep.
2. Run `AstraClient.exe` and sign in through your browser with a Microsoft account that has access to Minecraft: Java Edition.
3. Create or import an instance, choose your mods, and launch the game.

Astra stores your instances, worlds, skins, and settings in `%LOCALAPPDATA%\AstraClient`. You can replace the launcher folder when updating without moving your worlds.

## Under the hood

We open-sourced the launcher so you can check how it handles your account and your files. Here are a few places to start your review.

- **Microsoft sign-in.** You enter your password on Microsoft's sign-in page in your browser. Astra uses [OAuth with PKCE](crates/astra-core/src/auth/oauth.rs) and protects the saved refresh token with [Windows DPAPI](crates/astra-core/src/auth/store.rs).
- **Game downloads.** The [download code](crates/astra-core/src/minecraft/download.rs) shows how Astra retrieves game files and verifies them against expected hashes.
- **Player visibility.** The [presence code](crates/astra-core/src/presence.rs) shows how Astra tells its service that you're playing with the client.
- **Local recording.** [Astra Clips](crates/astra-clips/src) is off by default. When enabled, it keeps a rolling buffer in memory and captures the Minecraft window and game audio. Your microphone is excluded, and clips stay on your PC.

To check a downloaded ZIP, run the following command in PowerShell from your download folder. Replace the filename with the one you downloaded and compare the result with the SHA-256 checksum in the release notes.

```powershell
Get-FileHash .\AstraClient.zip -Algorithm SHA256
```

## Build your own client

You're welcome to fork Astra, adapt the launcher, or reuse individual components in your own Minecraft client. For example, you can build a new interface around the instance manager or use the Modrinth integration in your own launcher.

| Directory | What's inside |
| --- | --- |
| [astra-core](crates/astra-core/src) | Authentication, instance management, Minecraft downloads, and Modrinth integration |
| [astra-app](crates/astra-app/src) | Desktop interface and launcher workflows |
| [astra-clips](crates/astra-clips/src) | Video capture, replay buffer, MP4 export, and clip library |

On Windows, install [Rust](https://rustup.rs/) and the [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with **Desktop development with C++**. From the repository root, run:

```powershell
cargo build --release --locked -p astra-app
```

The resulting executable is `target\release\astra-client.exe`.

### License

Copyright © 2026 10Majestic10. The original Rust launcher code in `crates/astra-core`, `crates/astra-app`, and `crates/astra-clips` is licensed under the [MIT License](https://opensource.org/license/mit). You may use, modify, and distribute it, including in commercial projects. Include the copyright notice and the MIT license text with copies or substantial portions of the code.

This permission covers the launcher code only. The Astra name and logo, bundled mods, artwork, 3D models, and third-party dependencies have separate terms. Check their licenses before redistributing them.

---

Astra Client is an independent project. It is not affiliated with or endorsed by Mojang Studios or Microsoft. Minecraft is a trademark of Mojang Studios.
