# Localserver

Alternatif Laragon yang portable, open source, dan dibangun dengan Rust.
Windows-first, dengan inti yang dirancang agar bisa diport lintas platform.

Repository: <https://github.com/junioriqfar/localserver>

> Status: **prototipe awal v0.0.1**. UI, state management, tray, fondasi
> download/process, dan test sudah ada. Sudah lolos typecheck, 15 test frontend,
> 40 test Rust, clippy, release build, dan smoke test Windows. Supervisi service
> nyata, SSL, dan vhost otomatis menyusul sesuai roadmap di
> [`docs/PLANNING.md`](docs/PLANNING.md).

## Fitur yang sudah ada

- Tauri v2 + React + TypeScript + Tailwind + **shadcn/ui (Radix)**.
- UI bilingual Indonesia/English, tema terang/gelap, dan ikon aplikasi.
- Dashboard, Sites, Services, Databases, Settings dengan komponen shadcn
  (Select, DropdownMenu, Dialog, Tooltip, Tabs, Progress, Switch).
- Core Rust terpisah di `src-tauri/crates/localserver-core`: domain, config,
  storage, fondasi download manager, dan process supervisor.
- State site/service dengan persistensi JSON.
- System tray, hide-to-tray, single instance.
- 15 test frontend (Vitest + Testing Library) dan 40 test Rust.
- Mock API sehingga UI bisa dikembangkan lewat browser tanpa Tauri.

## Rencana v1

- PHP 8.2/8.3/8.4 per project.
- MySQL + PostgreSQL (unduh, start/stop, database/user).
- Nginx 80/443 sebagai reverse proxy, Apache internal 8080.
- Auto virtual host `<nama>.test` + hosts file.
- Local CA + HTTPS otomatis.
- Adminer, portable zip, auto-update.

## Versioning

Versi saat ini **0.0.1**. Setiap perubahan menaikkan patch: `0.0.2`, `0.0.3`,
dan seterusnya.

```bash
npm run version:bump          # 0.0.1 -> 0.0.2
node scripts/bump-version.mjs 0.0.5
```

Skrip memperbarui `package.json`, `tauri.conf.json`, Cargo app/core, dan versi
mock UI. Setelah itu perbarui `docs/PLANNING.md` dan `docs/HISTORY.md`.

## Prasyarat development

- Windows 10/11 x64.
- Rust stable dengan target MSVC (<https://rustup.rs>).
- Node.js 20+ dan npm.
- **Visual Studio 2022 Build Tools** dengan workload *Desktop development
  with C++* (MSVC x64 + Windows SDK) dan WebView2 runtime.

## Struktur

```text
src/                                  # React UI
src-tauri/                            # Tauri shell + commands + tray
src-tauri/crates/localserver-core/    # core Rust (tanpa Tauri)
docs/                                 # planning + history
scripts/bump-version.mjs              # versioning
```

## Menjalankan

```bash
npm install
npm run tauri dev
```

UI saja (tanpa Tauri, memakai mock data):

```bash
npm run dev
```

## Pemeriksaan

```bash
npm run check
cd src-tauri
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cd ..
npm run tauri build -- --no-bundle
```

Build release menghasilkan `src-tauri/target/release/localserver.exe`.

## Dokumentasi

- [`docs/PLANNING.md`](docs/PLANNING.md) — scope, arsitektur, milestone,
  risiko, referensi teknis.
- [`docs/HISTORY.md`](docs/HISTORY.md) — catatan perubahan; selalu diperbarui.

## Lisensi

[MIT](LICENSE).
