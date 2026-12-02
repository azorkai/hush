<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/art/banner-dark.png">
    <img src="docs/art/banner-light.png" width="800" alt="hush, a native Signal client for the desktop: the conversation view with frosted glass panes over a real nature photo">
  </picture>
</p>

<h1 align="center">hush: a lightweight, native Signal desktop client in Rust</h1>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-2E6F5E" alt="License: AGPL-3.0"></a>
  <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-2E6F5E" alt="Platforms: Windows, macOS, Linux">
  <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/built%20with-Rust-2E6F5E?logo=rust&amp;logoColor=white" alt="Built with Rust"></a>
</p>

**hush is an unofficial, open-source desktop client for the Signal messenger, written in
Rust.** It is a lightweight alternative to the Electron-based Signal Desktop: no Electron,
no WebView, no bundled browser, just one native binary that draws its own UI with
[egui](https://github.com/emilk/egui), for Windows, macOS and Linux.

hush runs as a **linked device** next to your phone, the same way Signal Desktop does,
and all of the encryption comes from Signal's own [libsignal](https://github.com/signalapp/libsignal).

> **Status: early MVP.** Linking, the chat list, history, text messages, read receipts
> and incoming images are implemented. It has not yet been tested end to end against
> a real phone. Do not rely on it for anything important yet.

## Why

|                                   | Signal Desktop 8.36.0 (Electron) | hush 0.1.0 |
|-----------------------------------|----------------------------------|------------|
| Download, Windows x64             | 137 MiB installer <sup>1</sup>   | 38.7 MiB single `.exe` <sup>2</sup> |
| Installed size, Windows x64       | to be measured                   | 38.7 MiB (one file, nothing else) |
| RAM, idle with a few chats open   | to be measured                   | to be measured |
| Runtime                           | Chromium + Node.js               | none (native code, wgpu) |

<sup>1</sup> `signal-desktop-win-x64-8.36.0.exe`, 143,904,144 bytes, as listed in
`https://updates.signal.org/desktop/latest.yml` on 2026-12-01.
<sup>2</sup> `target/release/hush.exe`, 40,553,472 bytes: `cargo build --release` on Windows 11, x86_64-pc-windows-msvc, Rust 1.95, thin LTO. No size tuning yet; about 1.1 MiB of it is the embedded Inter font and three background photos.

Numbers marked "to be measured" will be filled in with a reproducible method
(same account, same chats, working set after 5 minutes idle). Nothing in this table
is estimated.

## Features

Implemented; only linking up to the QR code has been exercised against the real service so far.

- [x] Link as a secondary device: the QR code is drawn natively, no image files
- [x] Encrypted local database (SQLCipher); its key lives in the OS credential store
- [x] Contacts and groups synced from your phone (Signal's Storage Service)
- [x] Chat list with previews, unread counts and search
- [x] Conversation history, day separators, grouped bubbles, sender names in groups
- [x] Send and receive text, 1:1 and groups
- [x] Delivery and read receipts (shown on your messages, sent for theirs, synced to your phone)
- [x] Incoming images (JPEG, PNG, GIF first frame, WebP), decoded off the UI thread with size limits
- [x] Desktop notifications
- [x] Light and dark theme (follows the system, or pick one), frosted glass over a choice of
      CC0 nature photos, a soft gradient or a plain background; Inter as the UI font
- [ ] Tray icon and "close to tray" (the hook is in place: `src/platform.rs`)
- [ ] Sending attachments, reactions, replies, edits, stickers, stories
- [ ] Voice and video calls (out of scope)

## Screens

<table>
  <tr>
    <td align="center" width="50%"><img src="docs/screens/link-live.png" alt="hush link screen showing a real Signal linking QR code on a frosted glass card"><br><sub>Link a device (real code)</sub></td>
    <td align="center" width="50%"><img src="docs/screens/chats-light.png" alt="hush chat list in the light theme with previews, unread badges and search"><br><sub>Chats</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><img src="docs/screens/conversation-dark.png" alt="hush conversation in the dark theme with sent bubbles in pine green and read receipts"><br><sub>Conversation, dark</sub></td>
    <td align="center" width="50%"><img src="docs/screens/group-dark.png" alt="hush group chat in the dark theme with sender names and a received photo"><br><sub>Group with a photo</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><img src="docs/screens/settings-light.png" alt="hush appearance popover with the theme switch and background photo thumbnails"><br><sub>Appearance: theme and background</sub></td>
    <td align="center" width="50%"><img src="docs/screens/gradient-light.png" alt="hush chat window over the soft gradient background in the light theme"><br><sub>Soft gradient background</sub></td>
  </tr>
</table>

More in [docs/screens](docs/screens): every scene in light and dark, and the expired-code
state with its "new code" button.

`link-live.png` shows a real code from Signal's provisioning service (it expired the
moment the program exited). The other screens use built-in demo data
(`hush --demo`). All of them are rendered offscreen by `hush --snapshot`.

The panes are frosted glass over a real photo. egui has no backdrop blur, so hush blurs a
small copy of the photo once, when the background or theme changes, and each pane samples
that copy at the screen position it covers. Colors, type, spacing and the glass recipe are
written down in [docs/DESIGN.md](docs/DESIGN.md); photo and font credits are in
[assets/CREDITS.md](assets/CREDITS.md).

## Security

- **This is not an official Signal client.** It is an independent project and is not
  reviewed or endorsed by Signal.
- **No cryptography of our own.** All protocol work (Signal Protocol sessions, sealed
  sender, provisioning, attachment encryption) is done by
  [libsignal](https://github.com/signalapp/libsignal) through
  [libsignal-service-rs](https://github.com/whisperfish/libsignal-service-rs) and
  [presage](https://github.com/whisperfish/presage). hush is UI, storage glue and
  plumbing.
- **Local data is encrypted.** Messages, keys and contacts live in one SQLCipher
  database. Its 256-bit key is generated from the OS random number generator and kept
  in the Windows Credential Manager, the macOS Keychain or the Secret Service on Linux.
  It is passed to SQLCipher as a raw key, never written anywhere else, never logged.
- **Attachments stay in memory.** Downloaded images are decrypted into memory only and
  are not written to disk.
- **Logs** (`hush.log` in the data folder) never contain message text, keys, linking
  codes or group keys. Dependencies are capped at `warn` because some of them log
  message metadata at debug level; raising `HUSH_LOG` above that is for debugging only.
- **Linking only.** hush cannot register a phone number and never tries to; it only
  links to an existing account, and only when you ask it to.
- New safety numbers are currently trusted automatically (as presage's `OnNewIdentity::Trust`);
  a visible safety-number-change notice is on the list.
- Link previews: when you send a message containing a link, presage may fetch that page to
  build a preview, which reveals your IP address to that site.

## Using it

1. Start `hush`. It asks Signal for a linking code and shows it as a QR code.
2. On your phone: Signal, Settings, Linked devices, Link new device, scan the code.
3. Contacts and groups sync; new messages arrive as long as hush runs.

`hush --reset` deletes the local database and its key. Remove the device under
Linked devices on your phone as well.

Other flags: `--demo` (made-up chats, no network), `--system-titlebar` (use the system
window frame instead of hush's own title bar), `--snapshot out.png --scene
link|link-expired|chats|conversation|group|settings [--light] [--background mist|coast|lake|gradient|plain]`,
`--snapshot out.png --scene link --live`.

Appearance (theme and background) is set from the sliders button in the title bar and
saved in `appearance.txt` next to the database.

## Building

You need a recent stable Rust (tested with 1.95), a C compiler and `protoc` on your `PATH`.
There is no OpenSSL, CMake or BoringSSL requirement.

```sh
cargo build --release
```

### Windows

1. Rust with the MSVC toolchain (`rustup default stable-x86_64-pc-windows-msvc`) and the
   Visual Studio Build Tools ("Desktop development with C++").
2. `protoc`: `winget install Google.Protobuf`, or run `scripts\setup-windows.ps1`, which
   downloads protoc 36.2 into `.tools\protoc`, then add it to `PATH`:
   `$env:PATH = "$PWD\.tools\protoc\bin;$env:PATH"`.
3. `cargo build --release`. The binary is `target\release\hush.exe`; it opens no console.

Build problems we hit, and how they are solved in this repo:

| Problem | Cause | Fix |
|---|---|---|
| `protoc binary not found: cannot find binary path` | `libsignal-account-keys` builds its protobufs with rust-protobuf, which only looks on `PATH` (setting `PROTOC` is not enough) | put `protoc` on `PATH` |
| `Missing environment variable OPENSSL_DIR` from `libsqlite3-sys` | presage's SQLCipher fork insists on an OpenSSL path on Windows even when its pure-Rust crypto provider is used | `.cargo/config.toml` sets placeholder `OPENSSL_LIB_DIR`/`OPENSSL_INCLUDE_DIR`; nothing reads them and no OpenSSL is linked |
| SQLCipher needs OpenSSL 3 on Windows/macOS | presage's default `bundled-sqlcipher` | hush uses `bundled-sqlcipher-custom-crypto` (RustCrypto AES/HMAC/PBKDF2) |
| BoringSSL (CMake, NASM, libclang) | only needed by presage's `cdsi` feature (phone-number discovery via libsignal-net) | `cdsi` is off; contacts come from the Storage Service sync |

### macOS

`brew install protobuf`, then `cargo build --release`. Not yet tested by us.

### Linux

`sudo apt install protobuf-compiler build-essential` (Debian/Ubuntu),
then `cargo build --release`. A Secret Service provider (GNOME Keyring, KWallet) must be
running for the database key. Not yet tested by us.

### Pinned versions

Everything Signal-related is pinned, and `Cargo.lock` starts from presage's own lock
file, so the versions are the ones presage's CI builds together:

| Crate | Revision |
|---|---|
| presage, presage-store-sqlite | git `529da9b` (2026-11-28) |
| libsignal-service-rs | git `bd40cb4` |
| libsignal (libsignal-protocol, -core, ...) | tag `v0.108.2` |
| libsqlite3-sys (SQLCipher) | whisperfish/rusqlite fork `2a42b33` |

## Tests

```sh
cargo test
```

UI tests render the app offscreen (wgpu, software rasterizer, no window) on demo data and
compare against `tests/snapshots/*.png`; one decodes the drawn QR code back to the link.
After an intended visual change: `UPDATE_SNAPSHOTS=1 cargo test --test ui`. The image
comparisons run on Windows only for now, since the reference images use Windows fonts.

## Design

```
UI thread (eframe/egui)            backend thread (tokio current-thread + LocalSet)
  HushApp ── Command ──────────▶   presage Manager ── libsignal ── Signal servers
          ◀───────── Event ─────   SqliteStore (SQLCipher)
```

The UI only knows the types in `src/model.rs`. The real backend (`src/backend/signal.rs`)
and the demo backend (`src/backend/demo.rs`) both speak that protocol, which is how the
screenshots and tests run without an account. presage's futures are not `Send`, so the
whole Signal side lives on one thread.

## FAQ

**Is hush a Signal Desktop alternative?**
Yes. hush is an unofficial native desktop client for Signal. It links to your existing
Signal account as a secondary device, like Signal Desktop, but it is a single native Rust
binary instead of an Electron app.

**Is it safe? Does hush implement its own encryption?**
No custom cryptography. All Signal Protocol work is done by Signal's libsignal through
presage and libsignal-service-rs. The local database is encrypted with SQLCipher and its
key is kept in the OS credential store. hush is new and has not been audited; see
[Security](#security).

**Does it need a phone?**
Yes. hush cannot register a phone number. You link it from the Signal app on your phone
(Settings, Linked devices).

**Which platforms does it run on?**
Windows, macOS and Linux. Windows is the platform tested so far.

**Does it support voice and video calls?**
Not yet. Text messages, groups, read receipts and incoming images work; calls are out of
scope for now.

**Why Rust and egui instead of Electron?**
A native app starts faster, uses less memory and ships as one file. hush's Windows build
is a 38.7 MiB single executable; the official installer is 137 MiB.

## License and legal

hush is licensed under the **GNU Affero General Public License v3.0 only** (see
[LICENSE](LICENSE)), because it links presage and libsignal, which are AGPL-3.0.
The embedded Inter font is under the SIL Open Font License 1.1 and the background photos
are CC0; see [assets/CREDITS.md](assets/CREDITS.md).

Signal is a trademark of Signal Technology Foundation / Signal Messenger LLC. hush is
not affiliated with, endorsed by or connected to Signal in any way. It talks to the
Signal service with the open-source libraries the Signal community maintains; using it
is subject to Signal's terms of service.
