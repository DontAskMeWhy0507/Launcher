# Launcher

Launcher được xây dựng bằng **Rust + GPUI** (GPU-accelerated native desktop app trên Windows).

## Giao diện chính

![Dark](Assets/dark.png)
Dark screen

![Light](Assets/light.png)
Light screen

## Tính năng

- App launcher for games and apps (GPU-accelerated 120 FPS UI)
- Multi-threaded Auto-Scan apps and games on PC (`rayon` + `IShellLinkW`)
- Support drag & drop `.exe`, `.lnk`, folders from Windows Explorer
- Support high-quality 256px icon extraction & local PNG caching
- System Tray background mode (`--background`) & GitHub Releases auto-update
