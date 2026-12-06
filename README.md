# Localserver

Alternatif Laragon yang portable, open source, dan dibangun dengan Rust.
Windows-first, dengan inti yang dirancang agar bisa diport lintas platform.

Repository: <https://github.com/junioriqfar/localserver>

> Status: **prototipe awal v0.0.10**. UI, state management, tray, katalog stack
> v1 lengkap, database supervision/provisioning, Web Stack Nginx/Apache/PHP-CGI,
> serta vhost Nginx otomatis + sync hosts via helper UAC sudah ada. Sudah lolos
> typecheck, 23 test frontend, 100 core + 6 app test Rust (+5 unduhan nyata),
> clippy, release build, dan smoke test Windows. SSL, vhost Apache, dan
> pemulihan status service menyusul sesuai roadmap di
> [`docs/PLANNING.md`](docs/PLANNING.md).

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
- Web Stack: start/stop Nginx, Apache, dan PHP-CGI pool per versi, health/PID,
  log, serta port editor (default Nginx 8080/8443, Apache 8081).
- Vhost Nginx otomatis dari folder `wwwroot` + sync hosts `.test` via helper
  UAC; site dibuka lewat `http://<nama>.test:8080`. Vhost Apache menyusul.
- State site/service dengan persistensi JSON.
- System tray, hide-to-tray, single instance.
- 23 test frontend (Vitest + Testing Library), 100 core + 6 app test Rust, dan
  5 test unduhan nyata.
- Mock API sehingga UI bisa dikembangkan lewat browser tanpa Tauri.

## Rencana v1

- PHP 8.2/8.3/8.4 per project.
- MySQL + PostgreSQL (unduh, start/stop, database/user).
- Nginx front proxy (default 8080/8443; 80/443 via helper UAC menyusul),
  Apache internal 8081.
- Auto virtual host `<nama>.test` + hosts file (Nginx selesai; Apache menyusul).
- Local CA + HTTPS otomatis.
- Adminer, portable zip, auto-update.

## Versioning

Versi saat ini **0.0.10**. Setiap perubahan menaikkan patch: `0.0.11`, `0.0.12`,
dan seterusnya.

```bash
npm run version:bump          # 0.0.10 -> 0.0.11
node scripts/bump-version.mjs 0.0.11
```

> Kredensial database (admin dan aplikasi) disimpan lokal di
> `data/credentials.json` dan `data/databases.json` sebagai plaintext.
> Jangan bagikan folder portable yang sudah diinisialisasi.

> Sync hosts membutuhkan persetujuan UAC. Helper hanya menerima domain
> `.test` yang tervalidasi dan menulis blok bertag di hosts file.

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
