# Developer Instruction

Tai lieu nay mo ta workflow chuan cho developer khi phat trien, test, dong goi va release Launcher (Rust + GPUI).

## 1. Toolchain yeu cau

- Rust toolchain (`rustc`, `cargo` — `stable-x86_64-pc-windows-gnu` voi MSYS2 UCRT64 GCC/windres hoac `x86_64-pc-windows-msvc`).
- Inno Setup 6 (`C:\Program Files (x86)\Inno Setup 6\ISCC.exe`).

## 2. Bump version truoc khi release

Phai sua cung luc o 3 noi:

1. `Cargo.toml`:
   ```toml
   version = "5.0.0"
   ```
2. `build.rs` & `app.manifest`:
   - `FileVersion`: `"5.0.0.0"`
   - `ProductVersion`: `"5.0.0"`
   - `app.manifest`: `version="5.0.0.0"`
3. `LauncherSetup.iss`:
   ```ini
   AppVersion=5.0.0
   ```

## 3. Test & Lint

```powershell
cargo test
cargo clippy --all-targets -- -D warnings
```

## 4. Build Release & Stage `dist\Launcher`

```powershell
cargo build --release
New-Item -ItemType Directory -Force -Path dist\Launcher\Data, dist\Launcher\Assets\Icons | Out-Null
Copy-Item target\release\Launcher.exe dist\Launcher\Launcher.exe -Force
Copy-Item Data\launchers.json dist\Launcher\Data\launchers.json -Force
Copy-Item Assets\Icons\apps.png, Assets\Icons\apps.ico dist\Launcher\Assets\Icons\ -Force
```

Kiem tra version cua file publish:

```powershell
[System.Diagnostics.FileVersionInfo]::GetVersionInfo('F:\launcher\dist\Launcher\Launcher.exe') |
Select-Object FileVersion,ProductVersion,OriginalFilename
```

Kiem tra log runtime tai:

```text
%APPDATA%\Launcher\Launcher-error.log
```

## 5. Build installer bang Inno Setup

```powershell
& 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe' 'LauncherSetup.iss'
Get-Item Output\LauncherSetup.exe | Select-Object FullName,Length,LastWriteTime
[System.Diagnostics.FileVersionInfo]::GetVersionInfo('F:\launcher\Output\LauncherSetup.exe') |
Select-Object FileVersion,ProductVersion
```

## 6. GitHub Release & Auto-Update

- Tag format: `V5.0.0` (title `V5.0.0`).
- Upload asset: `F:\launcher\Output\LauncherSetup.exe`.
- Updater goi `https://api.github.com/repos/DontAskMeWhy0507/Launcher/releases/latest` (co web redirect fallback khi rate-limit) va tai asset `.exe` co chu `Setup`.
