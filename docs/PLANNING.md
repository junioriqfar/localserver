# Localserver — Planning

> Status: **v0.0.10 — Nginx vhost + hosts helper UAC**, 2026-12-06.
> Dokumen ini adalah sumber kebenaran untuk scope, arsitektur, dan roadmap.
> Setiap perubahan kode wajib memperbarui bagian terkait dan menambah entri di
> [`HISTORY.md`](./HISTORY.md).

## 1. Visi

Localserver adalah alternatif Laragon yang **portable, cepat, open source, dan
dibangun dengan Rust**. Fokus awal Windows 10/11 x64, tetapi inti aplikasi
dirancang agar tidak terikat Windows supaya bisa diport ke macOS/Linux.

Prinsip:

- Portable: aplikasi, data, website, dan binary stack dapat berada dalam satu
  folder dan dipindah ke drive/USB lain.
- Transparan: konfigurasi berupa file yang bisa dibaca dan di-diff.
- Aman secara default: bind ke `127.0.0.1`, elevasi hanya saat diperlukan.
- Offline-friendly setelah stack terunduh.
- Open source (MIT) dan mudah dikontribusikan.

## 2. Keputusan final (hasil interview)

| Area | Keputusan |
| --- | --- |
| Platform | Windows 10/11 x64; arsitektur inti lintas platform |
| UI | Tauri v2 + React + Vite + Tailwind + shadcn/ui (Radix) |
| Bahasa UI | Bilingual Indonesia + English (i18n) |
| Scope v1 | Prototipe: core services, vhost otomatis, SSL lokal |
| Kualitas v1 | Prototipe eksplorasi; test minimal namun nyata |
| PHP | 8.2, 8.3, 8.4; versi dipilih per project |
| Database | MySQL + PostgreSQL, dukungan setara di v1 |
| Web server | Nginx + Apache; Nginx front 8080/8443, Apache internal 8081 (port tinggi, editor UI) |
| Sumber binary | Unduh on-demand dari sumber resmi/mirror terpercaya |
| Apache Windows | Apache Lounge (Apache tidak merilis binary Windows resmi) |
| Vhost | Semua folder di `wwwroot` otomatis menjadi `<nama>.test` |
| SSL | Root CA lokal sendiri + auto-trust Windows, HTTPS otomatis |
| Port | Web default 8080/8443/8081 (dapat diubah di UI); 80/443 + helper UAC menyusul |
| Database admin | Adminer untuk MySQL + PostgreSQL |
| Lifecycle | Tray app tetap hidup saat jendela ditutup |
| Distribusi | Full portable zip (app + data + stack satu folder) |
| Auto-update | In-app cek update, unduh & pasang zip baru dari GitHub Releases |
| Auto-start | Opsional saat login Windows |
| Penyimpanan | JSON untuk config/state sekarang; SQLite untuk log/job menyusul |
| Kredensial DB | Password acak 32 hex, disimpan di `data/credentials.json` |
| Port DB | Default 3306/5432; dapat diubah dari UI dengan deteksi bentrok |
| Provisioning DB | User default = nama database; password acak 32 hex; akses lokal |
| Vhost | Auto `<nama>.test` dari folder wwwroot; Nginx vhost; Apache vhost menyusul |
| Hosts | One-shot helper elevated (UAC) dengan validasi domain `.test` |
| Lisensi | MIT |
| Versioning | Baseline 0.0.1; setiap perubahan menaikkan patch (0.0.2, 0.0.3, dst.) |

## 3. Scope

### 3.1 Masuk v1

- Manajemen versi PHP 8.2/8.3/8.4 per site.
- MySQL dan PostgreSQL: unduh, start/stop, buat database/user, log.
- Nginx sebagai front proxy (default 8080/8443; 80/443 + helper UAC
  menyusul), Apache internal 8081 untuk site Apache.
- PHP-CGI pool per versi 8.2/8.3/8.4 (port 9003/9002/9001).
- Auto virtual host `<nama>.test` dari pemindaian `wwwroot`.
- Edit hosts file dengan helper elevated + flush DNS.
- Local CA, sertifikat per site, trust ke Windows Root store.
- Unduh binary on-demand dengan verifikasi checksum.
- Tray, single instance, hide-to-tray.
- Tema terang/gelap dan UI bilingual.
- Adminer untuk administrasi MySQL/PostgreSQL.
- Paket portable zip + updater in-app.

### 3.2 Tidak masuk v1 (roadmap v2)

- Quick create app (WordPress, Laravel, dsb.).
- Terminal embedded (PTY + xterm.js).
- Mail catcher (SMTP testing).
- Redis, Node, service tambahan lain.
- MariaDB.
- Tunnel/share publik (ngrok/cloudflared).
- Installer MSI/NSIS (distribusi utama tetap portable zip).

### 3.3 Non-goals

- Menjadi hosting/produksi server.
- Menggantikan Docker secara umum.
- Mendukung Windows 32-bit atau ARM64 pada v1.
- Menjalankan banyak versi PHP sebagai FPM (tidak tersedia resmi di Windows).

## 4. Arsitektur

### 4.1 Stack aplikasi

- **Shell/desktop:** Tauri 2.13 (WebView2), identifier
  `com.localserver.desktop`.
- **Core:** crate `src-tauri/crates/localserver-core` berisi domain, config,
  storage, download, dan process tanpa dependensi Tauri.
- **Backend:** Rust stable (edition 2024), `serde`, `serde_json`, `ureq`
  (rustls), `sha2`, `zip`, `command-group`, `uuid`.
- **Frontend:** React 19, Vite 8, TypeScript 6, Tailwind CSS 4, shadcn/ui
  (Radix), lucide-react.
- **Testing:** Rust unit tests + Vitest 5 + Testing Library.
- **Plugin Tauri aktif:** `single-instance`, `opener`. Tray memakai fitur
  `tray-icon`.

### 4.2 Layout folder portable

```text
Localserver/
  Localserver.exe
  data/
    config.json          # port, tld, preferensi runtime
    sites.json           # daftar site
    logs.sqlite          # menyusul: log & riwayat job
    mysql/               # datadir MySQL
    mysql.ini            # konfigurasi MySQL
    postgres/            # datadir PostgreSQL
    credentials.json     # kredensial DB lokal (plaintext)
  www/                   # document root; tiap folder = satu site
  stack/
    php/8.2/ 8.3/ 8.4/
    nginx/
    apache/
    mysql/
    postgres/
    adminer/
  logs/                  # log per service
  certs/                 # root CA + sertifikat leaf
```

Path diturunkan dari lokasi executable (`storage::portable_root`). Mode dev
menulis ke `src-tauri/target/debug/data`, `www`, dan `stack`.

### 4.3 Model jaringan

| Komponen | Port default | Catatan |
| --- | --- | --- |
| Nginx | 8080 / 8443 | Front proxy; dapat diubah di UI |
| Apache | 8081 | Internal, di-proxy Nginx untuk site Apache; dapat diubah |
| php-cgi 8.2 | 9003 | Satu pool per versi PHP |
| php-cgi 8.3 | 9002 | |
| php-cgi 8.4 | 9001 | Default |
| MySQL | 3306 | Bind `127.0.0.1`; dapat diubah di UI |
| PostgreSQL | 5432 | Bind `127.0.0.1`; dapat diubah di UI |
| Adminer | via PHP | Disajikan sebagai site `.test` |

Alur request:

```text
Browser -> <site>.test (hosts)
        -> Nginx :8080/:8443 (TLS menyusul)
           -> site PHP/Nginx -> php-cgi pool sesuai versi PHP site
           -> site Apache    -> 127.0.0.1:8081 (vhost Apache)
                                -> mod_proxy_fcgi -> php-cgi pool
```

Catatan riset:

- PHP-FPM tidak tersedia di build Windows. Gunakan `php-cgi.exe` yang
  disupervisi aplikasi; satu proses per versi.
- Nginx Windows masih beta dan efektif single-worker. Cukup untuk dev lokal.
- `mod_php` tidak dipakai karena satu Apache hanya bisa memuat satu versi PHP
  TS; `mod_proxy_fcgi` menjaga multi-versi per site.

### 4.4 Elevasi dan hosts

- Bind port tinggi (8080/8443/8081) tidak butuh admin; bind 80/443, edit
  hosts, dan trust CA membutuhkan admin (helper UAC menyusul).
- Aplikasi utama tetap non-elevated. Helper elevated dijalankan on-demand.
- IPC helper memakai named pipe dengan ACL user saat ini dan **verb
  allowlist** (mis. `hosts.add`, `hosts.remove`, `ca.trust`, `ca.untrust`),
  bukan eksekusi command arbitrer.
- Perubahan hosts memakai blok bertag Localserver + backup + flush DNS.
- Windows hosts tidak mendukung wildcard; satu entri per site.

### 4.5 SSL lokal

- `rcgen` membuat root CA sekali dan leaf certificate per site (SAN
  `<site>.test`).
- Root CA di-install ke Windows `Root` store; leaf dipakai Nginx.
- Regenerasi leaf saat site ditambah/dihapus; tombol repair CA disediakan.
- Firefox tidak otomatis memakai Windows trust store; dokumentasikan.

### 4.6 Supervisi service

- Supervisor di `localserver-core::process`: `ServiceProcessSpec`, status
  (`stopped/starting/running/stopping/error`), spawn process tree via
  `command-group`, env command, log redirection, graceful stop + force kill,
  dan health-check command.
- MySQL/PostgreSQL: start/stop, health, log, port dinamis, provisioning.
- Nginx/Apache/PHP-CGI: start/stop, health TCP, log, generated config,
  PHP-CGI pool per versi PHP, dan port editor di UI.
- Stop graceful: `nginx -s quit`, `httpd -k shutdown`, `mysqladmin shutdown`,
  `pg_ctl stop -m fast`; PHP-CGI force-kill setelah timeout singkat.
- Health check start dengan polling; status `starting/running/error`.
- Log per service di `logs/` dan ditampilkan lewat dialog di UI.
- MySQL/PostgreSQL memakai `datadir` terpisah dan port yang dideteksi agar
  tidak bentrok dengan instalasi sistem.
- Status service disimpan di memori; pemulihan setelah app restart /
  orphan cleanup belum diimplementasikan.

### 4.7 Manajemen unduhan

- Manifest versi berisi URL, SHA256, ukuran, dan versi.
- Unduh ke temp, verifikasi checksum, ekstrak ke folder staging, lalu rename
  atomik ke `stack/`.
- Progres dikirim ke UI via event/channel Tauri.
- Sumber:
  - PHP: `windows.php.net` (NTS untuk php-cgi; TS hanya bila benar-benar perlu).
  - MySQL: ZIP resmi 8.4 LTS (default), tanpa installer.
  - PostgreSQL: EDB binaries ZIP (resmi ditautkan postgresql.org).
  - Nginx: ZIP resmi nginx.org (stable).
  - Apache: Apache Lounge Win64.
  - Adminer: single-file PHP.
- Binary MySQL tidak dibundel secara default untuk menghindari kewajiban
  redistribusi GPL; diunduh on-demand.
- Integrasi 0.0.2: embedded manifest
  (`localserver-core/assets/stack-manifest.json`) berisi Adminer 6.3.2;
  katalog + install end-to-end lewat `localserver-core::stack`, command Tauri
  `get_stack_catalog` / `install_stack_component`, event progres
  `stack-install-progress`, dan tab Komponen di halaman Services. File
  terpasang: `stack/adminer/6.3.2/adminer.php`.
- Integrasi 0.0.3: manifest berisi PHP 8.4.28, 8.3.37, dan 8.2.36 (NTS,
  Windows x64, vs17/vs16) dengan URL resmi windows.php.net, SHA-256, dan
  ukuran persis. Install arsip end-to-end ke `stack/php/<versi>/php.exe`.
- Integrasi 0.0.4: Nginx 1.30.8 dan Apache 2.4.71 (Apache Lounge Win64 VS18)
  ditambahkan dengan archive root masing-masing; hasil install:
  `stack/nginx/1.30.8/nginx.exe` dan
  `stack/apache/2.4.71/bin/httpd.exe`.
- Integrasi 0.0.5: MySQL 8.4.13.1 (ZIP resmi CDN MySQL) dan PostgreSQL 18.7
  (EDB binaries) ditambahkan; hasil install:
  `stack/mysql/8.4.13.1/bin/mysqld.exe` dan
  `stack/postgres/18.7/bin/postgres.exe`.
- Seluruh komponen v1 kini tersedia di katalog: Adminer, Nginx, Apache, PHP
  8.2/8.3/8.4, MySQL, dan PostgreSQL. Inisialisasi datadir dan kontrol
  service belum termasuk.
- Manifest masih embedded; remote manifest bertanda tangan menyusul.

### 4.8 Vhost engine

- Scan folder level-1 di `www/`; sanitasi nama; tambahkan site baru dengan
  Nginx + PHP minor terbaru. Site Apache dilewati dengan catatan (vhost Apache
  menyusul).
- Generate Nginx server block per site: `server_name <domain>`, root
  `www/<name>`, FastCGI pool sesuai versi PHP site.
- Hosts: blok bertag `# Localserver begin` / `# Localserver end`, backup,
  dan flush DNS.
- Helper elevated one-shot (UAC) menerima request domain tervalidasi `.test`;
  app utama tidak menulis hosts tanpa elevasi.
- Apply vhost: scan sites, generate config, sync hosts via helper, restart
  Nginx bila sedang berjalan.
- Site disajikan lewat HTTP port tinggi (default 8080); SSL/HTTPS menyusul.
- Konfigurasi dihasilkan dari template Rust, bukan diedit manual.
- `sites.json` menyimpan preferensi site.

### 4.9 Data dan konfigurasi

Saat ini:

- `data/config.json`: `tld`, `httpPort` (8080), `httpsPort` (8443),
  `apachePort` (8081), `mysqlPort`, `postgresPort`.
- `data/sites.json`: array site.
- `data/mysql/` + `data/mysql.ini`: datadir dan konfigurasi MySQL.
- `data/postgres/`: datadir PostgreSQL.
- `data/nginx/`, `data/apache/`, `data/php/<versi>/`: generated config web.
- `data/credentials.json`: kredensial admin acak MySQL/PostgreSQL (plaintext lokal).
- `data/databases.json`: database/user aplikasi hasil provisioning + password.
- `data/hosts-sync-request.json` + `hosts-sync-result.json`: payload helper UAC.
- `C:\Windows\System32\drivers\etc\hosts.localserver.bak`: backup hosts saat sync.
- `data/logs/`: log database, Nginx, Apache, PHP-CGI, access log.
- `localStorage`: preferensi UI (`language`, `theme`).

Menyusul (M1/M2):

- SQLite untuk log service dan riwayat unduhan/job.
- Migrasi config ke skema berversi dan validasi.

### 4.10 UI

- Seluruh kontrol memakai shadcn/ui (Radix): Button, Card, Badge, Input,
  Label, Select, DropdownMenu, Tooltip, Dialog, Progress, ScrollArea,
  Separator, Switch, dan Tabs. Tidak ada dropdown native.
- Sidebar: Dashboard, Sites, Services, Databases, Settings; indikator runtime
  dan progress layanan.
- Dashboard: statistik layanan/site/PHP/SSL, status service, daftar site,
  ringkasan environment.
- Sites: tambah site, vhost & hosts card (apply via UAC), buka browser lewat
  `http://<domain>:<port>`, dialog konfirmasi hapus, indikator PHP/server/HTTP.
- Services: tab Web Stack (Nginx/Apache/PHP-CGI: start/stop, status/PID,
  health, port editor, dialog log) dan tab Komponen (katalog lengkap Adminer,
  Nginx, Apache, PHP 8.2/8.3/8.4, MySQL, PostgreSQL; install + progress).
- Databases: status installed/initialized, inisialisasi datadir, kredensial
  lokal (show/hide), start/stop service, health/PID, ubah port dengan deteksi
  bentrok, dialog log tail, provisioning database/user + kredensial aplikasi,
  data dir, Adminer (soon).
- Settings: switch tema, Select bahasa, runtime read-only pada prototipe.
- Palet emerald/teal + netral hangat, ikon lucide, tooltip untuk aksi ikon,
  tema terang/gelap, dan ikon aplikasi Localserver.
- Fallback mock API saat berjalan di browser tanpa Tauri, memudahkan
  pengembangan UI dan test.

## 5. Milestones

### M0 — Fondasi (selesai 2026-12-06)

- [x] Interview kebutuhan 4 ronde dan keputusan final.
- [x] Riset teknis sumber binary, arsitektur web server, SSL, elevation.
- [x] Scaffold Tauri 2 + React + TypeScript + Tailwind.
- [x] UI shell bilingual + tema + mock API.
- [x] Migrasi seluruh kontrol ke shadcn/ui + redesign visual + ikon aplikasi.
- [x] Backend skeleton: state JSON, commands, tray, single instance.
- [x] Unit test frontend (15) dan Rust workspace (40).
- [x] Toolchain C++ desktop + Windows SDK; `cargo test` hijau.
- [x] Release build + smoke test runtime (tray, single instance).
- [x] Versioning 0.0.1 + skrip `npm run version:bump`.
- [x] Dokumentasi planning/history.

### M1 — Service nyata + unduhan (selesai 2026-12-06)

- [x] Refactor inti domain ke crate `localserver-core` agar bisa dites tanpa
      dependensi Tauri.
- [x] Fondasi download manager: manifest berversi, SHA-256, safe path,
      staging install, ekstraksi ZIP anti zip-slip, downloader HTTP/mock +
      progress.
- [x] Integrasi download manager untuk Adminer: embedded manifest, katalog,
      command Tauri, event progress, dan tab Komponen di UI.
- [x] Manifest + install PHP 8.2.36, 8.3.37, 8.4.28 (NTS, archive, SHA-256).
- [x] Manifest + install Nginx 1.30.8 dan Apache 2.4.71 (archive, SHA-256).
- [x] Manifest + install MySQL 8.4.13.1 dan PostgreSQL 18.7 (archive, SHA-256).
- [x] Fondasi process supervisor: process tree, graceful stop, health command,
      env, log redirection, status; teruji dengan proses Windows nyata.
- [x] Inisialisasi datadir MySQL/PostgreSQL + kredensial acak tersimpan.
- [x] Service supervision MySQL/PostgreSQL: start/stop, health, log, port
      dinamis + deteksi bentrok.
- [x] Provisioning database/user + kredensial aplikasi (akses lokal teruji).
- [x] Supervisi Nginx + Apache + PHP-CGI per versi dengan generated config.
- [x] Log viewer database + web stack lewat dialog UI.

### M2 — Vhost + elevasi

- [x] Scan `www/` + sinkronisasi `sites.json`.
- [x] Generator config Nginx per site + FastCGI pool per versi PHP.
- [x] Helper elevated one-shot untuk hosts via UAC + validasi domain `.test`.
- [x] Status vhost/hosts, restart Nginx untuk apply config.
- [ ] Generator vhost Apache per site.
- [ ] Rollback aman bila config invalid dan sinkronisasi hosts saat site dihapus.

### M3 — SSL + Adminer

- [ ] Root CA, trust store, leaf per site, perbaikan CA.
- [ ] Adminer site + kredensial database.
- [ ] Halaman status keamanan (CA trusted, HTTPS aktif).

### M4 — Rilis portable

- [x] Packaging portable zip + exe dan auto-release GitHub Actions
      (tag `vX.Y.Z`, artifact zip/exe/`SHA256SUMS.txt`).
- [ ] Auto-start saat login.
- [ ] Updater in-app (manifest bertanda tangan, helper luar folder).
- [ ] Branding final, dokumentasi pengguna, code signing.

### v2

Quick create app, terminal embedded, mail catcher, Redis/Node, MariaDB,
tunnel.

## 6. Testing

### 6.1 Yang sudah ada

Frontend (Vitest + Testing Library, 23 test):

- `src/lib/i18n.test.ts` — terjemahan ID/EN + interpolasi.
- `src/lib/sites.test.ts` — normalisasi/validasi nama site dan domain.
- `src/lib/api.test.ts` — persistensi port web + validasi bentrok mock.
- `src/test/app.test.tsx` — dashboard, bahasa, tambah site, Adminer,
  MySQL init, lifecycle/provisioning PostgreSQL, Nginx start/stop/log,
  dan apply vhost/hosts (mock UAC).

Rust (`cargo test --workspace`, 100 core + 6 app + 5 ignored):

- Core `config` / `domain` — default port/TLD, serialisasi camelCase, daftar
  PHP, normalisasi/validasi nama site, kelengkapan service.
- Core `download` — manifest berversi (termasuk `targetFile`), checksum
  SHA-256, safe path, staging install, ekstraksi ZIP + zip-slip rejection,
  downloader HTTP/mock dengan progress.
- Core `stack` — katalog installed-state, install file tunggal, install
  arsip, idempotensi, error checksum, dan kontrak JSON catalog.
- Core `process` — state machine supervisor, graceful stop, force kill,
  health check, spawn failure, env command, log redirection, dan start/stop
  proses Windows nyata.
- Core `database` — deteksi datadir initialized, credential store, password
  acak 32 hex, port config, spec service MySQL/PostgreSQL, health, log tail,
  deteksi port bentrok, provisioning database/user via mysql/psql (SQL file
  sementara, validasi identifier, reserved `root`/`postgres`), dan init +
  start/stop + provisioning nyata lewat test ignored.
- Core `web` — generator php.ini, nginx.conf, rewrite httpd.conf, spec
  Nginx/Apache/PHP-CGI, health TCP, log path, port editor validation,
  Nginx vhost per site, dan test HTTP nyata Nginx→PHP + Apache lewat test
  ignored.
- Core `hosts` — blok hosts bertag, backup, validasi domain `.test`,
  deteksi sync/stale, dan helper mode `--hosts-sync` (UAC one-shot).
- Test ignored `installs_adminer_from_upstream` — unduhan nyata Adminer dari
  GitHub + verifikasi checksum + file hasil install; dijalankan manual dan
  lulus.
- Test ignored `installs_php_releases_from_upstream` — unduhan nyata PHP
  8.2.36, 8.3.37, 8.4.28 dari windows.php.net, install arsip, dan verifikasi
  `php.exe`; dijalankan manual dan lulus.
- Test ignored `installs_web_servers_from_upstream` — unduhan nyata Nginx
  1.30.8 dan Apache 2.4.71, install arsip, serta verifikasi `nginx.exe` dan
  `httpd.exe`; dijalankan manual dan lulus.
- Test ignored `installs_databases_from_upstream` — unduhan nyata MySQL
  8.4.13.1 dan PostgreSQL 18.7 (~670 MB), install arsip, inisialisasi datadir
  pada port bebas, start + health + log, provisioning database/user, query
  sebagai user baru, lalu stop; lulus dalam 619 detik.
- Test ignored `starts_web_stack_from_upstream` — install PHP 8.4, Nginx, dan
  Apache; start PHP-CGI + Nginx + Apache di port bebas; HTTP GET dengan
  `Host: site.test` ke Nginx (hasil `vhost-ok`) dan `index.html` ke Apache
  (hasil `apache-ok`); stop. Mode arsip lokal lulus 23 detik; mode live
  upstream gagal karena TLS `UnknownIssuer` di jaringan saat itu.
- Helper mode `localserver.exe --hosts-sync` diuji non-elevated: gagal menulis
  hosts (Access denied) dan menulis result JSON dengan benar; jalur sukses
  UAC perlu verifikasi manual.

### 6.2 Status verifikasi (2026-12-06, v0.0.10)

| Pemeriksaan | Hasil |
| --- | --- |
| `npm run check` | Lulus; typecheck + 23/23 test + build |
| `npm run build` | Lulus; 533,23 kB JS (gzip 155,11 kB), 69,96 kB CSS (gzip 11,95 kB); warning chunk >500 kB |
| `cargo test --workspace` | Lulus, 100 core + 6 app test (5 ignored) |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lulus |
| `cargo build --workspace` | Lulus |
| `cargo test -p localserver-core installs_databases_from_upstream -- --ignored` | Lulus; install + init + start + provisioning + akses user + stop nyata (619 detik) |
| `cargo test -p localserver-core starts_web_stack_from_upstream -- --ignored` (arsip lokal) | Lulus; vhost Nginx→PHP + Apache HTTP GET nyata (23 detik) |
| `npm run tauri build -- --no-bundle` | Lulus; `localserver.exe` v0.0.10 |
| Smoke test runtime | Lulus; window "Localserver", single-instance menolak instance kedua |
| Visual check | Dashboard via Edge headless; tab Komponen memakai design system yang sama dan diuji Vitest |
| `npm run version:bump` | Berhasil set 0.0.10 di semua manifest |
| `.github/workflows/release.yml` | Auto-release portable zip + exe + SHA256SUMS; v0.0.9 terbit sukses |

**Toolchain C++ (resolved 2026-12-06):** VS Installer menambahkan
`Microsoft.VisualStudio.Component.VC.Tools.x86.x64` dan
`Microsoft.VisualStudio.Component.Windows11SDK.26100`. `vswhere`
mengonfirmasi komponen, `excpt.h` dan `lib/x64/msvcrt.lib` tersedia.

### 6.3 Strategi berikutnya

- Test integrasi orchestrator untuk komponen arsip besar dengan fixture lokal.
- Integration test generator config Nginx/Apache (snapshot string).
- Test hosts block dan rollback.
- Test vhost Nginx + hosts block sudah ada; lanjut test vhost Apache, SSL,
  dan UAC helper sukses secara manual.
- Smoke test manual untuk perubahan port saat service berhenti dan trust CA.
- CI Windows: release workflow menjalankan frontend check, Rust test, build,
  packaging, dan publikasi GitHub Release.

Perintah:

```bash
npm run check
cd src-tauri
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cd ..
npm run tauri build -- --no-bundle
```

## 7. Risiko dan mitigasi

| Risiko | Dampak | Mitigasi |
| --- | --- | --- |
| Nginx Windows beta, single worker | Throughput rendah | Cukup untuk dev; dokumentasikan |
| php-cgi tanpa FPM | Manajemen proses manual | Supervisor per versi + restart |
| Updater zip portable tidak didukung Tauri | Update kompleks | Manifest bertanda tangan + helper luar folder + rollback |
| UAC untuk hosts/CA/port | UX terganggu | Helper on-demand + allowlist IPC |
| Port 80/443 butuh admin dan mudah bentrok | Service gagal start | Default port tinggi 8080/8443/8081 + editor UI; 80/443 + helper UAC menyusul |
| Apache `-k shutdown` lambat | Stop bisa fallback force kill | Timeout 10 detik + force kill; log tetap tersedia |
| Helper hosts UAC belum diuji otomatis | Sync hosts bisa gagal di rilis | Uji manual jalur UAC; result JSON + pesan error jelas |
| Apache vhost belum ada | Site Apache belum bisa `.test` | Catatan di UI; vhost Apache patch berikutnya |
| TLS upstream gagal di jaringan tertentu | Test live gagal | Mode arsip lokal untuk verifikasi vhost; live test tetap disediakan |
| Port PHP-CGI tetap 9001-9003 | Bentrok bila port dipakai | Validasi bentrok dengan web/DB port; editor pool port menyusul |
| MySQL GPL bila dibundel | Kewajiban lisensi | Unduh on-demand, sediakan notice bila bundling |
| `caching_sha2_password` MySQL 8.4 | Klien lama gagal | Dokumentasi + opsi user auth |
| Antivirus/SmartScreen | Binary diblokir | Code signing saat rilis, tanpa exclusion otomatis |
| Trust store Firefox berbeda | Peringatan SSL | Dokumentasikan langkah import manual |
| PHP build butuh VC++ Runtime (VS16/VS17) | php.exe gagal start | Sertakan VC++ Redistributable atau dokumentasikan prerequisite |
| Binary database besar (MySQL/PostgreSQL) | Unduhan lama, disk besar | Unduh on-demand + checksum; tampilkan ukuran sebelum install |
| Kredensial DB plaintext di `data/credentials.json` + `data/databases.json` | Bocor bila folder dibagikan | Batasi izin folder; pertimbangkan DPAPI/credential manager di rilis berikutnya |
| Provisioning user yang sudah ada di server (bukan di store) | Password user lama ikut berubah | Nama admin reserved; dokumentasikan; validasi existing user pada patch berikutnya |
| Bundle frontend >500 kB | Waktu muat awal | Code-splitting pada patch UI berikutnya |
| Status service hilang saat app restart / proses orphan | UI tidak tahu service masih hidup | Health probe saat startup + orphan cleanup pada patch berikutnya |
| Port DB berubah saat service berjalan | Konflik/refused | UI mengunci edit port saat running; backend menolak |
| VC++ Redistributable | Binary tidak jalan | Bootstrap/dokumentasi prerequisite |
| Toolchain C++ tidak lengkap | Build Rust gagal | Resolved 2026-12-06: VC.Tools + Windows 11 SDK terpasang |
| Path > 260 karakter | Instalasi gagal | Path pendek + dukungan long path |
| Konflik MySQL/PostgreSQL sistem | Bentrok port/service | Datadir terpisah, port configurable, deteksi |
| Manifest URL/checksum basi | Unduhan gagal | Manifest berversi + verifikasi checksum + update berkala |
| Bundle frontend membesar (shadcn/Radix) | Waktu muat awal | Code-splitting bila perlu; saat ini 465 kB JS |

## 8. Referensi teknis

Riset dilakukan 2026-12-06; verifikasi ulang versi sebelum implementasi.

### PHP

- Unduhan Windows: <https://windows.php.net/download/>
- Apache mod_php: <https://www.php.net/manual/en/install.windows.apache2.php>
- FPM (tidak untuk Windows): <https://www.php.net/manual/en/install.fpm.php>

### Database

- MySQL 8.4 ZIP: <https://dev.mysql.com/downloads/mysql/8.4.html>
- Inisialisasi datadir: <https://dev.mysql.com/doc/refman/8.4/en/data-directory-initialization.html>
- PostgreSQL binaries (EDB): <https://www.enterprisedb.com/download-postgresql-binaries>
- `initdb`: <https://www.postgresql.org/docs/current/app-initdb.html>
- `pg_ctl`: <https://www.postgresql.org/docs/current/app-pg-ctl.html>
- Lisensi PostgreSQL: <https://www.postgresql.org/about/licence/>

### Web server

- Nginx Windows: <https://nginx.org/en/docs/windows.html>
- Nginx proxy: <https://nginx.org/en/docs/http/ngx_http_proxy_module.html>
- Nginx FastCGI: <https://nginx.org/en/docs/http/ngx_http_fastcgi_module.html>
- Apache Lounge: <https://www.apachelounge.com/download/>
- `mod_proxy_fcgi`: <https://httpd.apache.org/docs/2.4/mod/mod_proxy_fcgi.html>

### Tauri

- Rilis: <https://github.com/tauri-apps/tauri/releases>
- Membuat proyek: <https://v2.tauri.app/start/create-project/>
- System tray: <https://v2.tauri.app/learn/system-tray/>
- Single instance: <https://v2.tauri.app/plugin/single-instance/>
- Updater: <https://v2.tauri.app/plugin/updater/>
- Prasyarat: <https://v2.tauri.app/start/prerequisites/>

### Rust dan Windows

- `runas`: <https://docs.rs/runas/latest/runas/>
- Named pipes: <https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipes>
- `hostsfile`: <https://docs.rs/hostsfile/latest/hostsfile/>
- `rcgen`: <https://docs.rs/rcgen/latest/rcgen/>
- `certutil`: <https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/certutil>
- `command-group`: <https://docs.rs/command-group/latest/command_group/>
- `ureq`: <https://docs.rs/ureq/latest/ureq/>
- `sha2`: <https://docs.rs/sha2/latest/sha2/>
- `zip`: <https://docs.rs/zip/latest/zip/>
- `portable-pty`: <https://docs.rs/portable-pty/latest/portable_pty/>
- Tauri commands: <https://v2.tauri.app/develop/calling-rust/>
- Batas MAX_PATH: <https://learn.microsoft.com/en-us/windows/win32/fileio/maximum-file-path-limitation>
- UAC: <https://learn.microsoft.com/en-us/windows/security/application-security/application-control/user-account-control/how-it-works>

### Lainnya

- Adminer: <https://www.adminer.org/>
- Lisensi PHP: <https://www.php.net/license/3_01.txt>
- Lisensi Nginx: <https://nginx.org/LICENSE>
- Lisensi MySQL Community (GPLv2): <https://www.mysql.com/products/community/>

## 9. Pertanyaan terbuka

1. Sertifikat code signing rilis: punya/diadaan?
2. Frekuensi update manifest versi PHP/MySQL/PostgreSQL/Nginx.
3. Apakah installer MSI/NSIS diperlukan di luar portable zip?
4. Branding final (ikon awal sudah dibuat dari `public/localserver.svg`).
5. Apakah auto-start memakai plugin Tauri `autostart` atau registry langsung.
6. Prioritas 0.0.11: Apache vhost + SSL lokal, atau pemulihan status
   service setelah restart?

## 10. Protokol update dokumen

Setiap perubahan:

1. Tentukan versi: baseline 0.0.1; setiap perubahan menaikkan patch dengan
   `npm run version:bump` (atau `node scripts/bump-version.mjs 0.0.2`).
2. Tambahkan entri tanggal di `HISTORY.md` (terbaru di atas) berisi versi,
   apa yang berubah, keputusan, dan hasil verifikasi.
3. Perbarui status milestone/scope di dokumen ini bila relevan.
4. Catat risiko baru atau referensi teknis baru.
5. Jangan hapus entri history lama; koreksi dengan entri baru.
6. Setelah push, workflow `Release` membuat tag `vX.Y.Z` dan GitHub Release
   (portable zip + exe + `SHA256SUMS.txt`) bila versi tersebut belum punya
   release. Cek tab Actions bila gagal.
