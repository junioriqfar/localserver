# Localserver

Alternatif Laragon yang portable, open source, dan dibangun dengan Rust.
Windows-first, dengan inti yang dirancang agar bisa diport lintas platform.

Repository: <https://github.com/junioriqfar/localserver>

> Status: **prototipe awal v0.0.8**. UI, state management, tray, katalog stack
> v1 lengkap, inisialisasi + start/stop MySQL/PostgreSQL, port dinamis, log,
> dan provisioning database/user sudah ada. Sudah lolos typecheck, 19 test
> frontend, 77 core + 1 app test Rust (+4 unduhan nyata), clippy, release
> build, dan smoke test Windows. Supervisi web stack, SSL, dan vhost otomatis
> menyusul sesuai roadmap di [`docs/PLANNING.md`](docs/PLANNING.md).

## Fitur yang sudah ada

- Tauri v2 + React + TypeScript + Tailwind + **shadcn/ui (Radix)**.
- UI bilingual Indonesia/English, tema terang/gelap, dan ikon aplikasi.
- Dashboard, Sites, Services, Databases, Settings dengan komponen shadcn
  (Select, DropdownMenu, Dialog, Tooltip, Tabs, Progress, Switch).
- Core Rust terpisah di `src-tauri/crates/localserver-core`: domain, config,
  storage, download manager, process supervisor, dan stack installer.
- Katalog stack di tab **Services → Komponen**; install Adminer, Nginx,
  Apache, PHP 8.2/8.3/8.4 (NTS), MySQL 8.4, dan PostgreSQL 18 end-to-end
  dengan download, verifikasi SHA-256, dan progress.
- Inisialisasi datadir MySQL/PostgreSQL dari halaman **Databases** dengan
  password acak; kredensial lokal dapat ditampilkan/disembunyikan.
- Start/stop MySQL/PostgreSQL, health check, PID, log tail, dan port yang bisa
  diubah dengan deteksi bentrok.
- Provisioning database/user dari UI; user default = nama database, password
  acak, dan akses lokal. Kredensial aplikasi disimpan di `data/databases.json`.
- State site/service dengan persistensi JSON.
- System tray, hide-to-tray, single instance.
- 19 test frontend (Vitest + Testing Library), 77 core + 1 app test Rust, dan
  4 test unduhan nyata.
- Mock API sehingga UI bisa dikembangkan lewat browser tanpa Tauri.

## Rencana v1

- PHP 8.2/8.3/8.4 per project.
- MySQL + PostgreSQL (unduh, start/stop, database/user).
- Nginx 80/443 sebagai reverse proxy, Apache internal 8080.
- Auto virtual host `<nama>.test` + hosts file.
- Local CA + HTTPS otomatis.
- Adminer, portable zip, auto-update.

## Versioning

Versi saat ini **0.0.8**. Setiap perubahan menaikkan patch: `0.0.9`, `0.0.10`,
dan seterusnya.

```bash
npm run version:bump          # 0.0.8 -> 0.0.9
node scripts/bump-version.mjs 0.0.9
```

> Kredensial database (admin dan aplikasi) disimpan lokal di
> `data/credentials.json` dan `data/databases.json` sebagai plaintext.
> Jangan bagikan folder portable yang sudah diinisialisasi.

Skrip memperbarui `package.json`, `tauri.conf.json`, Cargo app/core, dan versi
mock UI. Setelah itu perbarui `docs/PLANNING.md` dan `docs/HISTORY.md`.

## GitHub Releases otomatis

Setiap push ke `main` memicu `.github/workflows/release.yml`. Jika tag
`v<versi>` belum punya release, workflow menjalankan test, build Windows, lalu
membuat GitHub Release berisi:

- `Localserver-v<versi>-portable.zip` — exe + LICENSE + README
- `Localserver-v<versi>.exe` — standalone
- `SHA256SUMS.txt`

Belum ada code signing; Windows SmartScreen dapat menampilkan peringatan.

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
