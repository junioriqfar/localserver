# Localserver — History

Catatan kronologis pekerjaan. **Entri terbaru di atas.** Setiap perubahan kode
wajib menambah entri di sini dan memperbarui `PLANNING.md` bila scope/arsitektur
berubah.

---

## 2026-12-06 — v0.0.10: Nginx vhost + hosts helper UAC

### Scope

- Scan folder `wwwroot`; folder baru menjadi site Nginx otomatis dengan PHP
  minor terbaru.
- Generate Nginx vhost per site (`<nama>.test`) dengan FastCGI pool sesuai
  versi PHP site.
- Sinkronisasi hosts file via one-shot helper elevated (UAC), blok bertag.
- Site dibuka lewat `http://<nama>.test:<httpPort>` (default 8080).
- Vhost Apache belum termasuk; site Apache dilewati dengan catatan.
- SSL/HTTPS belum termasuk.

### Backend

- Core `hosts`: validasi domain `.test`, blok bertag, backup hosts, flush DNS,
  deteksi sync/stale, dan parsing request/result.
- Helper mode `localserver.exe --hosts-sync <request> <result>` berjalan
  sebelum Tauri init; menulis hosts sebagai admin dan result JSON.
- `runas` 1.2 dipakai dari app untuk menjalankan helper elevated.
- Core `web`: `VhostSite`, generator Nginx multi-server, mapping PHP minor ke
  pool, validasi domain duplikat.
- AppState: auto-scan `wwwroot`, merge sites.json, status vhost, apply vhost
  (generate config → sync hosts → restart Nginx bila berjalan), validasi
  lintas-port DB/web/PHP.
- Start Nginx memakai config vhost dari sites (bukan hanya default server).
- Command baru: `get_vhost_status`, `sync_vhosts`.

### Frontend

- Sites page: card Vhost & hosts, status synced/stale, tombol Apply dengan
  UAC, result sitesAdded/domains/restart, catatan Apache.
- Link site dan Dashboard memakai HTTP + port tinggi; badge SSL diganti
  HTTP port. Dashboard stat SSL diganti HTTP port.
- Mock state direset per test (`resetMockState`) agar suite deterministik;
  test save port UI yang flaky diganti test API persistensi port.
- Total test frontend: 23 (4 file).

### Verifikasi (v0.0.10)

| Perintah | Hasil |
| --- | --- |
| `npm run check` | Lulus; typecheck + 23/23 test + build (warning chunk >500 kB) |
| `npm run build` | Lulus; 533,23 kB JS (gzip 155,11 kB), 69,96 kB CSS (gzip 11,95 kB) |
| `cargo test --workspace` | Lulus; 100 core + 6 app test, 5 ignored |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lulus |
| Helper mode non-elevated | `--hosts-sync` gagal menulis hosts (Access denied), result JSON ditulis, hosts tidak berubah |
| `starts_web_stack_from_upstream` (arsip lokal) | Lulus; vhost Nginx→PHP + Apache HTTP GET (23 detik) |
| `npm run tauri build -- --no-bundle` | Lulus; `localserver.exe` v0.0.10 |
| Smoke test runtime | Lulus; window "Localserver", single-instance menolak instance kedua |
| `npm run version:bump` | 0.0.9 → 0.0.10 |

Catatan: test live upstream gagal karena TLS `UnknownIssuer` di jaringan saat
itu; mode arsip lokal (`LOCALSERVER_TEST_ARCHIVE_DIR`) dipakai untuk verifikasi.
Jalur sukses UAC helper belum diuji otomatis dan perlu verifikasi manual.

### Git

- Commit fitur v0.0.10 dan push ke
  `https://github.com/junioriqfar/localserver.git` (`main`).
- Push memicu workflow Release untuk membuat GitHub Release v0.0.10.

### Berikutnya (0.0.11)

- Vhost Apache per site, SSL lokal (CA + HTTPS), dan/atau pemulihan status
  service setelah app restart.
- Catatan: Apache vhost belum ada; hosts helper sukses UAC perlu manual test.

---

## 2026-12-06 — v0.0.9: Web Stack Nginx/Apache/PHP-CGI + port editor

### Scope

- Supervisi Nginx, Apache, dan PHP-CGI pool per versi PHP dari tab Web Stack.
- Default port tinggi: Nginx HTTP 8080, HTTPS 8443, Apache internal 8081,
  PHP-CGI 8.4/8.3/8.2 = 9001/9002/9003.
- Port web dapat diubah dari UI dengan validasi bentrok.
- Tidak memakai port 80/443 agar tidak butuh admin dan tidak bentrok Laragon.
- SSL dan vhost otomatis belum termasuk.

### Backend

- `AppConfig`: default web ports 8080/8443/8081; migrasi config lama 80/443
  ke port tinggi dan disimpan.
- Modul core `web`:
  - Generator `php.ini` (extension umum: curl, fileinfo, mbstring, openssl,
    pdo_mysql, pdo_pgsql, mysqli; timezone UTC).
  - Generator `nginx.conf` dengan fastcgi ke pool PHP tertinggi; root www;
    temp/pid/log di `data/`.
  - Rewrite `httpd.conf` Apache Lounge: SRVROOT, Listen, ServerName,
    DocumentRoot, log, PidFile.
  - Spec Nginx/Apache/PHP-CGI, health TCP, log path, port validation.
- AppState/commands: status Web Stack, start/stop Nginx/Apache/PHP, log,
  update web ports. Guard operasi web terpisah dari database.
- Validasi lintas-port: web port tidak boleh bentrok dengan DB port, Apache,
  atau PHP pool; DB port tidak boleh bentrok dengan Apache/PHP pool.
- Test ignored baru `starts_web_stack_from_upstream`: install PHP 8.4,
  Nginx, Apache; start PHP-CGI + Nginx + Apache di port bebas; HTTP GET
  `index.php` lewat Nginx (`nginx-php-ok`) dan `index.html` lewat Apache
  (`apache-ok`); stop. Lulus 60,89 detik.

### Frontend

- Tab Runtime diganti **Web Stack**: kartu Nginx, Apache, daftar PHP pool,
  status/PID, start/stop, log dialog, dan port editor.
- Port editor menampilkan error invalid/bentrok dan terkunci saat service
  berjalan.
- Mock Web Stack lengkap untuk pengembangan/test.
- Test baru: start/log/stop Nginx dan update port Web Stack. Total test
  frontend: 21. Test port sempat flaky karena race tombol disabled; assertion
  menunggu tombol enabled + timeout 3 detik.

### Verifikasi (v0.0.9)

| Perintah | Hasil |
| --- | --- |
| `npm run check` | Lulus; typecheck + 21/21 test + build (warning chunk >500 kB) |
| `npm run build` | Lulus; 526,53 kB JS (gzip 153,78 kB), 69,55 kB CSS (gzip 11,89 kB) |
| `cargo test --workspace` | Lulus; 92 core + 5 app test, 5 ignored |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lulus |
| `cargo test -p localserver-core starts_web_stack_from_upstream -- --ignored` | Lulus; Nginx+PHP-CGI+Apache HTTP GET nyata (61 detik) |
| `npm run tauri build -- --no-bundle` | Lulus; `localserver.exe` v0.0.9 |
| Smoke test runtime | Lulus; window "Localserver", single-instance menolak instance kedua |
| `npm run version:bump` | 0.0.8 → 0.0.9 |

### Git

- Commit fitur v0.0.9 dan push ke
  `https://github.com/junioriqfar/localserver.git` (`main`).
- Push memicu workflow Release untuk membuat GitHub Release v0.0.9.

### Berikutnya (0.0.10)

- Vhost generator + hosts helper, SSL lokal, dan/atau pemulihan status service
  setelah app restart.
- Catatan: Apache `-k shutdown` bisa fallback force kill setelah timeout;
  PHP-CGI selalu force-kill; port pool PHP masih tetap; service state belum
  dipulihkan setelah restart.

---

## 2026-12-06 — v0.0.8: provisioning database/user MySQL/PostgreSQL

### Scope

- Pengguna dapat membuat database + user aplikasi dari halaman Databases
  ketika service database berjalan.
- User default = nama database (dapat diubah), password acak 32 hex, akses
  lokal (MySQL: localhost + 127.0.0.1; PostgreSQL: role login).
- Kredensial aplikasi disimpan terpisah dari kredensial admin di
  `data/databases.json`.

### Backend

- Core `database`:
  - Tipe `ProvisionedDatabase` / `DatabaseProvisioning`, store
    `databases.json`, validasi identifier lowercase, reserved names, dan
    deteksi duplikat per kind.
  - Provisioning MySQL via `mysql.exe` (SQL dari file stdin, env `MYSQL_PWD`):
    create database, create/alter user lokal, grant, flush.
  - Provisioning PostgreSQL via `psql.exe` (SQL file sementara, env
    `PGPASSWORD`): create/alter role, create database bila belum ada,
    owner + grant.
  - Password tidak diletakkan di command line; file SQL sementara selalu
    dihapus; error tidak memuat password.
  - `root` ditambahkan ke reserved names agar provisioning tidak menimpa
    password admin MySQL.
- AppState/commands: `get_database_provisioning` dan async `create_database`,
  memakai guard operasi database dan mewajibkan service berstatus Running.
- Test ignored diperluas: setelah start MySQL/PostgreSQL, provisioning
  `app_db` + user, query `SELECT 1` sebagai user baru, lalu stop. Lulus
  618,87 detik.

### Frontend

- Halaman Databases mendapat seksi provisioning per engine: form database/
  username, daftar database yang sudah dibuat, password show/hide, port, dan
  validasi/error.
- Form dinonaktifkan saat service belum berjalan.
- Mock mode mendukung provisioning lengkap.
- Test baru: provisioning PostgreSQL + reveal password. Total test frontend:
  19.

### Verifikasi (v0.0.8)

| Perintah | Hasil |
| --- | --- |
| `npm run check` | Lulus; typecheck + 19/19 test + build (warning chunk >500 kB) |
| `npm run build` | Lulus; 507,79 kB JS (gzip 150,80 kB), 69,61 kB CSS (gzip 11,89 kB) |
| `cargo test --workspace` | Lulus; 77 core + 1 app test, 4 ignored |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lulus |
| `cargo test -p localserver-core installs_databases_from_upstream -- --ignored` | Lulus; install + init + start + provisioning + akses user + stop (619 detik) |
| `npm run tauri build -- --no-bundle` | Lulus; `localserver.exe` v0.0.8 |
| Smoke test runtime | Lulus; window "Localserver", single-instance menolak instance kedua |
| `npm run version:bump` | 0.0.7 → 0.0.8 |

### Git

- Commit fitur v0.0.8 dan push ke
  `https://github.com/junioriqfar/localserver.git` (`main`).
- Push memicu workflow Release untuk membuat GitHub Release v0.0.8.

### Berikutnya (0.0.9)

- Supervisi Nginx/Apache + php-cgi, atau vhost generator + hosts helper.
- Catatan: provisioning dapat mengubah password user yang sudah ada di server
  tetapi belum tercatat di store; reserved admin sudah diamankan. Store
  disimpan setelah SQL berhasil (bukan transaksional).
- Bundle frontend melewati 500 kB; code-splitting direncanakan.

---

## 2026-12-06 — v0.0.7: service supervision MySQL/PostgreSQL + port dinamis

### Scope

- MySQL dan PostgreSQL dapat di-start/stop dari halaman Databases.
- Health check, PID, log tail, dan port yang dapat diubah dari UI dengan
  deteksi bentrok.
- Port default tetap 3306/5432; konfigurasi tersimpan di `data/config.json`.

### Backend

- `AppConfig` ditambah `mysqlPort`/`postgresPort` (default 3306/5432) dengan
  dukungan config lama tanpa field tersebut.
- Process layer: `CommandSpec.env` dan `ServiceProcessSpec.log_path`;
  `SystemCommandRunner` menerapkan env dan mengalihkan stdout/stderr ke file
  log. Test env + log redirection ditambahkan.
- Core `database`:
  - `service_spec` untuk MySQL (`mysqld` + `mysqladmin`) dan PostgreSQL
    (`postgres` + `pg_ctl` + `pg_isready`).
  - `initialize_database` menerima port; `mysql.ini` memakai `mysqlx=OFF`
    agar X Plugin tidak bentrok.
  - `port_available`, `rewrite_mysql_config`, `tail_log`, dan update port
    kredensial.
- AppState menyimpan supervisor per database, men-start dengan health polling
  (max 30 detik), stop graceful (30 detik), status/PID, dan log tail dengan
  redaksi password pada pesan error.
- Command baru: `start_database`, `stop_database`, `update_database_port`,
  `get_database_log`; `get_database_status` kini menyertakan port, status,
  dan PID. Start/stop berjalan async via `spawn_blocking` + guard.
- Test ignored diperluas: install + init + start/health/log/stop MySQL dan
  PostgreSQL pada port bebas (tanpa bentrok Laragon). Lulus dalam 1.071 detik.

### Frontend

- Halaman Databases: badge service, PID, start/stop, refresh, dialog ubah port
  dengan validasi/bentrok, dialog log (ScrollArea + pre), dan alur init/
  kredensial yang sudah ada.
- Mock mode mendukung lifecycle start/stop, ubah port, dan log.
- Test baru: lifecycle PostgreSQL (init, start, log, stop, ubah port).
  Total test frontend: 18.

### Verifikasi (v0.0.7)

| Perintah | Hasil |
| --- | --- |
| `npm run check` | Lulus; typecheck + 18/18 test + build |
| `npm run build` | Lulus; 497,13 kB JS (gzip 148,70 kB), 69,31 kB CSS (gzip 11,84 kB) |
| `cargo test --workspace` | Lulus; 71 core + 1 app test, 4 ignored |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lulus |
| `cargo test -p localserver-core installs_databases_from_upstream -- --ignored` | Lulus; install + init + start/stop nyata (1.071 detik) |
| `npm run tauri build -- --no-bundle` | Lulus; `localserver.exe` v0.0.7 |
| Smoke test runtime | Lulus; window "Localserver", single-instance menolak instance kedua |
| `npm run version:bump` | 0.0.6 → 0.0.7 |

### Git

- Commit fitur v0.0.7 dan push ke
  `https://github.com/junioriqfar/localserver.git` (`main`).
- Push memicu workflow Release untuk membuat GitHub Release v0.0.7.

### Berikutnya (0.0.8)

- Supervisi Nginx/Apache + php-cgi, atau vhost generator + hosts helper.
- Catatan: status service di memori belum dipulihkan setelah app restart;
  health probe/orphan cleanup direncanakan pada patch berikutnya.

---

## 2026-12-06 — v0.0.6: inisialisasi datadir database + kredensial lokal

### Scope

- Setelah binary MySQL/PostgreSQL terpasang, pengguna dapat menginisialisasi
  datadir dari halaman **Databases**.
- Password dibuat acak (32 hex) dan disimpan lokal di `data/credentials.json`;
  UI dapat menampilkan/menyembunyikan password.
- Layout data: `data/mysql/`, `data/mysql.ini`, `data/postgres/`,
  `data/credentials.json`.

### Backend

- Modul baru `localserver-core::database`: tipe status/kredensial, deteksi
  datadir initialized, credential store, generator password `uuid` v4,
  dan inisialisasi MySQL/PostgreSQL.
- MySQL:
  - `mysqld --initialize-insecure` dengan `mysql.ini` portable.
  - Server sementara di port acak + `--init-file` untuk mengatur password root
    (localhost dan 127.0.0.1), lalu `mysqladmin shutdown` dengan `MYSQL_PWD`.
  - Log init disimpan di `data/mysql-init.log`; file SQL sementara selalu
    dihapus; password tidak pernah masuk command line/error.
- PostgreSQL:
  - `initdb -D data/postgres -U postgres -A scram-sha-256 --pwfile=<temp>
    --encoding=UTF8 --no-locale`; file password sementara dihapus.
- Datadir yang sudah ada tetapi belum initialized tidak dihapus otomatis;
  datadir yang dibuat lalu gagal di-init dibersihkan agar bisa retry.
- Command Tauri: `get_database_status`, async `initialize_database`
  (`spawn_blocking`, guard `AtomicBool`), didaftarkan di `lib.rs`.
- Flag MySQL divalidasi manual dengan binary 8.4.13.1 nyata sebelum implementasi.

### Frontend

- Halaman Databases dirombak: status installed/initialized, tombol
  inisialisasi, indikator proses, error/retry, serta panel kredensial dengan
  show/hide password, port, dan data dir.
- Mock mode mendukung alur init dan kredensial untuk pengembangan/test.
- Test baru: inisialisasi MySQL + reveal password. Total test frontend: 17.

### Verifikasi (v0.0.6)

| Perintah | Hasil |
| --- | --- |
| `npm run check` | Lulus; typecheck + 17/17 test + build |
| `npm run build` | Lulus; 486,75 kB JS (gzip 146,13 kB), 68,65 kB CSS (gzip 11,74 kB) |
| `cargo test --workspace` | Lulus; 59 test, 4 ignored |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lulus |
| `cargo test -p localserver-core installs_databases_from_upstream -- --ignored` | Lulus; install + init MySQL/PostgreSQL nyata (586 detik) |
| `npm run tauri build -- --no-bundle` | Lulus; `localserver.exe` v0.0.6 |
| Smoke test runtime | Lulus; window "Localserver", single-instance menolak instance kedua |
| `npm run version:bump` | 0.0.5 → 0.0.6 |

### Git

- Commit fitur v0.0.6 dan push ke
  `https://github.com/junioriqfar/localserver.git` (`main`).
- Push memicu workflow Release untuk membuat GitHub Release v0.0.6.

### Berikutnya (0.0.7)

- Service supervision nyata (start/stop Nginx/Apache/PHP/MySQL/PostgreSQL)
  dan/atau vhost generator + hosts helper. Menunggu keputusan pemilik proyek.

---

## 2026-12-06 — v0.0.5: MySQL + PostgreSQL, katalog stack v1 lengkap

### Scope

- Dua komponen database ditambahkan ke katalog stack: **MySQL 8.4.13.1** dan
  **PostgreSQL 18.7**.
- Katalog v1 kini lengkap: Adminer, Nginx, Apache, PHP 8.2/8.3/8.4, MySQL,
  PostgreSQL.
- Inisialisasi datadir dan kontrol service database belum termasuk; menjadi
  fokus patch berikutnya.

### Backend

- MySQL: ZIP resmi dari CDN MySQL,
  `https://cdn.mysql.com/Downloads/MySQL-8.4/mysql-8.4.13.1-winx64.zip`,
  SHA-256 `b96b1329…a43382`, ukuran 281.355.352 byte, archive root
  `mysql-8.4.13.1-winx64`.
- PostgreSQL: EDB binaries,
  `https://get.enterprisedb.com/postgresql/postgresql-18.7-3-windows-x64-binaries.zip`,
  SHA-256 `94467cc8…db6523`, ukuran 389.502.595 byte, archive root `pgsql`.
- URL diverifikasi dengan unduhan nyata; isi ZIP diperiksa untuk memastikan
  `mysqld.exe` dan `postgres.exe` berada di root yang benar.
- Test ignored baru `installs_databases_from_upstream` mengunduh ~670 MB,
  install kedua arsip, dan memverifikasi executable. Durasi 782,58 detik;
  lulus.
- Test normal tetap 53; total ignored test menjadi 4.

### Frontend

- Deskripsi MySQL/PostgreSQL ditambahkan di ID/EN.
- Mock catalog kini memuat seluruh 8 komponen; test memastikan MySQL
  8.4.13.1 dan PostgreSQL 18.7 tampil.
- Catatan katalog diperbarui: seluruh komponen v1 tersedia, inisialisasi
  database dan kontrol service menyusul.
- Total test frontend tetap 16.

### Verifikasi (v0.0.5)

| Perintah | Hasil |
| --- | --- |
| `npm run check` | Lulus; typecheck + 16/16 test + build |
| `npm run build` | Lulus; 477,96 kB JS (gzip 144,03 kB), 67,26 kB CSS (gzip 11,52 kB) |
| `cargo test --workspace` | Lulus; 53 test, 4 ignored |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lulus |
| `cargo test -p localserver-core installs_databases_from_upstream -- --ignored` | Lulus; MySQL + PostgreSQL nyata (782,58 detik) |
| `npm run tauri build -- --no-bundle` | Lulus; `localserver.exe` v0.0.5 |
| Smoke test runtime | Lulus; window "Localserver", single-instance menolak instance kedua |
| `npm run version:bump` | 0.0.4 → 0.0.5 |

### Git

- Commit fitur v0.0.5 dan push ke
  `https://github.com/junioriqfar/localserver.git` (`main`).
- Push memicu workflow Release untuk membuat GitHub Release v0.0.5.

### Berikutnya (0.0.6)

- Inisialisasi datadir MySQL/PostgreSQL + provisioning database/user, atau
  service supervision/vhost generator. Menunggu keputusan pemilik proyek.

---

## 2026-12-06 — v0.0.4: Nginx + Apache, auto-release GitHub Actions

### Scope

- Komponen web server ditambahkan ke katalog stack: **Nginx 1.30.8** dan
  **Apache 2.4.71** (Apache Lounge Win64 VS18).
- Auto-release GitHub Actions: setiap versi baru di `main` membuat tag
  `vX.Y.Z` + GitHub Release berisi portable zip, exe, dan `SHA256SUMS.txt`
  bila release untuk versi itu belum ada.

### Backend

- Entri manifest baru:
  - Nginx 1.30.8 — `https://nginx.org/download/nginx-1.30.8.zip`,
    SHA-256 `ccd0c03f…be1151`, ukuran 2.777.586 byte, archive root
    `nginx-1.30.8`.
  - Apache 2.4.71 — Apache Lounge
    `httpd-2.4.71-261112-Win64-VS18.zip`, SHA-256 `44961a92…29e1fc`,
    ukuran 14.518.924 byte, archive root `Apache24`.
- Hasil install diverifikasi: `stack/nginx/1.30.8/nginx.exe` dan
  `stack/apache/2.4.71/bin/httpd.exe`.
- Test ignored baru `installs_web_servers_from_upstream` mengunduh kedua build
  nyata dan install. Percobaan pertama gagal karena ambang ukuran exe >100 KB;
  `httpd.exe` memang hanya 29.696 byte (loader kecil). Ambang dibuat
  per-komponen; test lulus dalam 33,5 detik.
- Test normal tetap 53; ignored test menjadi 3 (Adminer, PHP, web server).

### Frontend

- Deskripsi Nginx/Apache ditambahkan di ID/EN.
- Mock catalog ditambah Apache dan Nginx; test memastikan Nginx 1.30.8 dan
  Apache 2.4.71 tampil di tab Komponen.
- Total test frontend tetap 16.

### Auto-release

- Workflow baru `.github/workflows/release.yml`:
  - Job `check` membaca versi dari `package.json` dan mengecek
    `gh release view v<versi>`.
  - Job `release` berjalan hanya jika release belum ada: `npm ci`,
    `npm run check`, `cargo test`, `tauri build --no-bundle`, lalu packaging
    portable zip + exe + `SHA256SUMS.txt` dan `gh release create`.
  - Permission `contents: write`, concurrency `release-main`, dan
    `workflow_dispatch`.
- Eksekusi pertama akan membuat release v0.0.4 setelah commit ini di-push.

### Verifikasi (v0.0.4)

| Perintah | Hasil |
| --- | --- |
| `npm run check` | Lulus; typecheck + 16/16 test + build |
| `npm run build` | Lulus; 477,43 kB JS (gzip 143,87 kB), 67,26 kB CSS (gzip 11,52 kB) |
| `cargo test --workspace` | Lulus; 53 test, 3 ignored |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lulus |
| `cargo test -p localserver-core installs_web_servers_from_upstream -- --ignored` | Lulus; Nginx + Apache nyata |
| `npm run tauri build -- --no-bundle` | Lulus; `localserver.exe` v0.0.4 |
| Smoke test runtime | Lulus; window "Localserver", single-instance menolak instance kedua |
| `npm run version:bump` | 0.0.3 → 0.0.4 |

### Git

- Commit fitur v0.0.4 dan push ke
  `https://github.com/junioriqfar/localserver.git` (`main`).
- Push memicu workflow Release untuk membuat GitHub Release v0.0.4.

### Berikutnya (0.0.5)

- Tambahkan MySQL/PostgreSQL ke katalog, atau lanjut ke service supervision
  nyata. Menunggu keputusan pemilik proyek.

---

## 2026-12-06 — v0.0.3: manifest + install PHP 8.2/8.3/8.4

### Scope

- Fitur 0.0.3: perluas katalog stack dengan PHP NTS Windows x64:
  PHP 8.4.28, 8.3.37, dan 8.2.36.
- Install arsip end-to-end ke `stack/php/<versi>/` dan verifikasi resmi.
- Nginx, Apache, MySQL, dan PostgreSQL belum dimasukkan.

### Backend

- Tiga entri PHP ditambahkan ke embedded manifest dengan URL resmi
  windows.php.net, SHA-256, dan ukuran byte persis:
  - 8.4.28: 35.384.096 byte, `php-8.4.28-nts-Win32-vs17-x64.zip`
  - 8.3.37: 34.185.054 byte, `php-8.3.37-nts-Win32-vs16-x64.zip`
  - 8.2.36: 33.785.611 byte, `php-8.2.36-nts-Win32-vs16-x64.zip`
- SHA-256 dicocokkan dengan `releases.json` resmi windows.php.net dan
  diverifikasi ulang setelah unduhan.
- Arsip PHP tidak memiliki folder root di dalam ZIP (`php.exe` ada di root),
  sehingga `archiveRoot` tidak diisi; installer memindahkan seluruh isi
  ekstraksi ke folder versi.
- Test ignored baru `installs_php_releases_from_upstream` mengunduh ketiga
  build nyata, install, dan memverifikasi `php.exe`. Test dijalankan manual:
  **2 ignored test lulus** (Adminer + PHP) dalam 18,25 detik.
- Test normal: 53 lulus; clippy bersih; fmt bersih.

### Frontend

- Katalog mock kini memuat Adminer + tiga PHP.
- Deskripsi PHP (NTS untuk Nginx/php-cgi) ditambahkan di ID/EN.
- Tombol install kini memiliki accessible name yang menyertakan komponen +
  versi (mis. “Pasang Adminer 6.3.2”), menghindari ambiguitas ketika ada
  beberapa tombol Pasang.
- Test aplikasi memverifikasi PHP 8.4.28 tampil dan flow install Adminer tetap
  berjalan. Total test frontend: 16.

### Verifikasi (v0.0.3)

| Perintah | Hasil |
| --- | --- |
| `npm run check` | Lulus; typecheck + 16/16 test + build |
| `npm run build` | Lulus; 476,98 kB JS (gzip 143,76 kB), 67,26 kB CSS (gzip 11,52 kB) |
| `cargo test --workspace` | Lulus; 53 test, 2 ignored |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lulus |
| `cargo test -p localserver-core -- --ignored` | Lulus; Adminer + PHP 8.2/8.3/8.4 nyata |
| `npm run tauri build -- --no-bundle` | Lulus; `localserver.exe` v0.0.3 |
| Smoke test runtime | Lulus; window "Localserver", single-instance menolak instance kedua |
| `npm run version:bump` | 0.0.2 → 0.0.3 |

### Git

- Commit fitur v0.0.3 dan push ke
  `https://github.com/junioriqfar/localserver.git` (`main`).

### Berikutnya (0.0.4)

- Tambahkan Nginx/Apache/MySQL/PostgreSQL ke katalog, atau lanjut ke service
  supervision nyata. Menunggu keputusan pemilik proyek.

---

## 2026-12-06 — v0.0.2: katalog stack + install Adminer end-to-end

### Scope

- Fitur pertama 0.0.2: katalog komponen stack + install Adminer melalui
  download manager. Komponen besar (PHP/Nginx/Apache/MySQL/PostgreSQL)
  menyusul di patch berikutnya.
- UI ditempatkan sebagai tab **Komponen** di halaman Services.
- Manifest embedded di repo; belum ada remote manifest.

### Backend

- `localserver-core/assets/stack-manifest.json` berisi Adminer 6.3.2
  (URL GitHub release, SHA-256, ukuran 588.974 byte, `targetFile`).
- Manifest mendukung `targetFile` dengan validasi safe path; ditambahkan
  `ComponentKind::slug()`, `embed_manifest()`, dan `embedded_manifest()`.
- Modul baru `localserver-core::stack`: path komponen, deteksi installed,
  katalog tersortir, install file tunggal, install arsip + `archive_root`,
  staging `.staging`, verifikasi checksum, idempotensi, dan pembersihan
  staging.
- Command Tauri: `get_stack_catalog`, async `install_stack_component`
  (`spawn_blocking` + `HttpDownloader`), event `stack-install-progress`,
  dan guard `AtomicBool` agar hanya satu install berjalan.
- Capability `core:event:default` ditambahkan untuk event listener frontend.
- Perbaikan TLS: `ureq` dengan fitur `native-tls` gagal saat unduhan nyata
  (`provider is Rustls but feature is not enabled`). Dependency diubah ke
  `ureq` dengan fitur `rustls`; unduhan Adminer nyata berhasil.

### Frontend

- Halaman Services kini memiliki tab **Runtime** dan **Komponen** (shadcn
  Tabs).
- Panel katalog stack: kartu Adminer, versi, ukuran, badge installed,
  tombol Install, progress bar, pesan sukses/error, retry, dan catatan
  komponen berikutnya.
- API frontend: `getStackCatalog`, `installStackComponent`,
  `onStackInstallProgress`; mock mode tetap berfungsi.
- Semua copy baru tersedia di ID/EN.
- Test baru: membuka Services → Komponen → install Adminer di mock mode.
- Total test frontend: 16.

### Verifikasi (v0.0.2)

| Perintah | Hasil |
| --- | --- |
| `npm run check` | Lulus; typecheck + 16/16 test + build |
| `npm run build` | Lulus; 476,53 kB JS (gzip 143,63 kB), 67,26 kB CSS (gzip 11,52 kB) |
| `cargo test --workspace` | Lulus; 53 test, 1 ignored |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lulus |
| `cargo test -p localserver-core -- --ignored` | Lulus; download Adminer nyata + checksum + file 588.974 byte |
| `npm run tauri build -- --no-bundle` | Lulus; `localserver.exe` v0.0.2 |
| Smoke test runtime | Lulus; window "Localserver", single-instance menolak instance kedua |
| `npm run version:bump` | 0.0.1 → 0.0.2 |

### Git

- Commit fitur v0.0.2 dan push ke
  `https://github.com/junioriqfar/localserver.git` (`main`).

### Berikutnya (0.0.3)

- Tambahkan manifest + install PHP/Nginx/Apache/MySQL/PostgreSQL, atau lanjut
  ke service supervision nyata. Menunggu keputusan pemilik proyek.

---

## 2026-12-06 — v0.0.1: shadcn/ui, redesign UI, fondasi M1, rilis awal

### Versioning

- Baseline proyek ditetapkan **0.0.1**. Setiap perubahan berikutnya menaikkan
  patch: 0.0.2, 0.0.3, dst.
- Ditambahkan `scripts/bump-version.mjs` dan `npm run version:bump`; skrip
  menyinkronkan `package.json`, `tauri.conf.json`, Cargo app/core, dan versi
  mock UI.
- Identifier aplikasi: `com.localserver.desktop`.

### UI/UX (agent frontend)

- Migrasi seluruh kontrol ke **shadcn/ui** berbasis Radix; native `<select>`
  di Sites dan Settings diganti shadcn Select; tema/bahasa memakai
  DropdownMenu; label memakai Label; konfirmasi hapus site memakai Dialog;
  filter service memakai Tabs; switch tema memakai Switch; aksi ikon memakai
  Tooltip; sidebar memakai Progress/ScrollArea/Separator.
- `components.json` (new-york, neutral, CSS variables) dan komponen registry
  ditambahkan: label, dropdown-menu, tooltip, separator, switch, dialog,
  progress, scroll-area, tabs.
- Redesign: palet emerald/teal + netral hangat, tipografi dan spacing lebih
  konsisten, ikon lucide di navigasi/page header/stat card/service/action,
  status badge lembut, empty state, hover/focus state, dukungan light/dark.
- Ikon aplikasi digenerate dari `public/localserver.svg`; aset template
  Vite/Tauri yang tidak dipakai dihapus.
- Dua tombol native tersisa (nav sidebar dan baris site dashboard) diubah
  menjadi shadcn Button.
- Visual dashboard diperiksa via Edge headless 1280×820.

### Backend Rust (agent backend)

- `src-tauri` menjadi workspace root; core diekstrak ke
  `src-tauri/crates/localserver-core` (config, domain, storage, download,
  process) tanpa dependensi Tauri. State/commands/tray tetap di app.
- Fondasi download: manifest berversi + validasi, SHA-256, safe path,
  staging install atomik, ekstraksi ZIP dengan proteksi zip-slip, downloader
  HTTP (ureq) + mock dengan progress callback.
- Fondasi process supervisor: spec proses, status state machine, spawn
  process tree via command-group, graceful stop + force kill, health-check
  command; teruji dengan proses Windows nyata.
- API command frontend tidak berubah. Start/stop service masih status-only,
  belum menjalankan Nginx/MySQL/PostgreSQL nyata.

### Verifikasi (v0.0.1)

| Perintah | Hasil |
| --- | --- |
| `npm run check` | Lulus; typecheck + 15/15 test + build |
| `cargo test --workspace` | Lulus; 40/40 test |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lulus |
| `cargo build --workspace` | Lulus |
| `npm run tauri build -- --no-bundle` | Lulus; `localserver.exe` v0.0.1 |
| Smoke test runtime | Lulus; window "Localserver", single-instance menolak instance kedua |
| Visual check | Dashboard via Edge headless; layout dan warna sesuai arah desain |

Bundle frontend: 465,13 kB JS (gzip 140,26 kB), 65,89 kB CSS (gzip 11,34 kB).

### Git

- Repo diinisialisasi (`main`), remote
  `https://github.com/junioriqfar/localserver.git`.
- Commit awal v0.0.1 dan push ke GitHub.

### Berikutnya (0.0.2)

- Integrasi download manager ke state/commands/UI + manifest versi nyata.
- Wiring supervisor ke Nginx/php-cgi/MySQL/PostgreSQL, log viewer, health.
- Setiap perubahan berikutnya wajib naik ke 0.0.2 sesuai kebijakan versioning.

---

## 2026-12-06 — M0 lanjutan: toolchain C++ diperbaiki, Rust test & release build hijau

### Perbaikan toolchain

- Percobaan pertama `setup.exe modify ... --wait` gagal (exit 87) karena opsi
  `--wait` tidak didukung installer.
- Percobaan kedua lewat PowerShell `Start-Process -Verb RunAs` exit 1 karena
  argumen `--installPath` terpotong di spasi (`C:\Program`).
- Percobaan ketiga berhasil (exit 0) dengan argument line ter-quote:
  `modify --installPath "C:\Program Files\Microsoft Visual Studio\2022\Enterprise"
  --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64
  --add Microsoft.VisualStudio.Component.Windows11SDK.26100 --quiet --norestart`.
- `vswhere -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64` kini
  mengembalikan path VS Enterprise.
  `VC/Tools/MSVC/14.44.35207/include/excpt.h` dan `lib/x64/msvcrt.lib`
  tersedia.

### Verifikasi Rust

- `cargo test`: **11/11 lulus**, 0 warning.
- Warning dead-code `www_dir`/`stack_dir` dihilangkan dengan
  `storage::ensure_layout()` yang membuat `data/`, `www/`, `stack/`, `logs/`,
  dan `certs/` saat bootstrap.
- `cargo fmt --check` lulus.

### Release build

- `npm run tauri build -- --no-bundle` lulus.
- Identifier diganti dari `com.localserver.app` ke
  `com.localserver.desktop` untuk menghilangkan warning konflik ekstensi
  bundle macOS; rebuild lulus.
- Artefak: `src-tauri/target/release/localserver.exe` (4,7 MB).

### Smoke test runtime

- Instance pertama berjalan dengan window title "Localserver".
- Instance kedua langsung exit; hanya satu proses tersisa (single-instance OK).
- Folder portable otomatis dibuat di samping exe: `data/`, `www/`, `stack/`,
  `logs/`, `certs/`.
- Proses dihentikan setelah verifikasi.

### Status

M0 selesai. Berikutnya M1: download manager, supervisi proses nyata, dan
refactor `localserver-core`.

---

## 2026-12-06 — M0: Interview, riset, scaffold, test, dokumentasi

### Interview kebutuhan

Empat ronde tanya-jawab dengan pemilik proyek menghasilkan keputusan:

- Windows 10/11 x64 dulu; inti dirancang lintas platform.
- Tauri v2 + React + Vite + Tailwind + shadcn-style.
- Prototipe: core services + auto vhost `.test` + SSL lokal.
- PHP 8.2/8.3/8.4; MySQL + PostgreSQL setara; Nginx + Apache.
- Nginx memegang 80/443, Apache internal 8080 via reverse proxy.
- Root CA lokal + auto-trust Windows.
- Binary diunduh on-demand; full portable zip; update in-app.
- Adminer untuk MySQL/PostgreSQL.
- Tray tetap hidup saat jendela ditutup.
- UI bilingual Indonesia/English; lisensi MIT.

Detail lengkap: [`PLANNING.md`](./PLANNING.md) §2.

### Riset teknis

Agent riset memvalidasi sumber resmi dan arsitektur. Temuan utama:

- PHP Windows: NTS untuk php-cgi/Nginx, TS untuk mod_php; FPM tidak tersedia.
- MySQL 8.4 LTS ZIP resmi tanpa installer; PostgreSQL via EDB binaries ZIP.
- Nginx Windows beta/single-worker; Apache Lounge untuk Apache Win64.
- Updater Tauri hanya MSI/NSIS; portable zip butuh updater kustom.
- Elevasi: `runas` + named pipe allowlist; hosts via `hostsfile`; CA via
  `rcgen` + cert store; proses via `command-group`; download via `reqwest`.
- Hosts Windows tanpa wildcard; Firefox tidak memakai trust store Windows.
- MySQL/PostgreSQL dapat berjalan bersamaan di port default.

Referensi lengkap: [`PLANNING.md`](./PLANNING.md) §8.

### Toolchain

- `winget install Rustlang.Rustup` berhasil.
- Terpasang: Rust 1.100.1, Cargo 1.100.1 (x86_64-pc-windows-msvc),
  rustup 1.29.3.
- Node 24.19.0, npm 11.17.0, git 2.49.0.
- Visual Studio Enterprise 2022 17.14.15 terpasang, tetapi **komponen C++
  desktop tidak lengkap**: tidak ada folder
  `VC/Tools/MSVC/14.44.35207/include`, hanya lib OneCore. Windows SDK
  10.0.26100.0 tersedia sebagian (UM libs ada, `msvcrt.lib` tidak ada).

### Scaffold aplikasi

- `create-tauri-app` 4.7.5, template `react-ts`, Tauri 2.
- Dependensi inti: Tauri 2.13.0, plugin single-instance 2.5.5, plugin opener
  2.7.3, React 19.3.1, Vite 8.4.1, TypeScript 6.0.3, Tailwind 4.3.5,
  Vitest 5.1.2, Testing Library, lucide-react.
- Konfigurasi: alias `@`, Tailwind v4, tema shadcn-style gelap/terang,
  `single-instance`, tray dengan hide-to-tray, jendela 1200×780.

### UI

- Layout sidebar + topbar + halaman.
- Halaman: Dashboard, Sites, Services, Databases, Settings.
- i18n ID/EN dengan interpolasi dan persistensi `localStorage`.
- Tema terang/gelap dengan persistensi.
- Mock API fallback saat dijalankan di browser (tanpa Tauri).
- Form tambah/hapus site, start/stop service, status badge, statistik.

File utama: `src/App.tsx`, `src/components/**`, `src/pages/**`,
`src/lib/i18n.tsx`, `src/lib/api.ts`, `src/index.css`.

### Backend Rust

- `state.rs`: snapshot aplikasi, site store, service store, persistensi JSON.
- `commands.rs`: `get_app_snapshot`, `add_site`, `remove_site`,
  `start_service`, `stop_service`.
- `domain/site.rs`: validasi/normalisasi nama site, domain, model site.
- `domain/service.rs`: model service v1 dan default port.
- `config.rs`: TLD/port default + daftar PHP.
- `storage.rs`: path portable, load/save JSON.
- `tray.rs`: menu Open/Quit, klik kiri membuka jendela.
- `lib.rs`: single instance, tray setup, hide saat close request.

Catatan: start/stop service masih **simulasi status**; belum menjalankan
proses nyata. Ini target M1.

### Test dan verifikasi

| Perintah | Hasil |
| --- | --- |
| `npm run typecheck` | Lulus |
| `npm run test` | 14 test lulus (3 file) |
| `npm run build` | Lulus; JS 290.83 kB (gzip 90.22 kB), CSS 25.42 kB |
| `npm run dev` smoke | HTTP 200 di `127.0.0.1:1420` (tanpa screenshot; browser automation host tidak terhubung) |
| `cargo fmt --check` | Lulus (semua file Rust ter-parse dan terformat) |
| `cargo test` | Gagal pada kompilasi `vswhom-sys` |

Detail kegagalan Rust: `excpt.h` tidak ditemukan karena header C++ MSVC tidak
terpasang. Linker sempat juga gagal `msvcrt.lib`; mengarahkan `LIB` ke lib
OneCore + UCRT/UM membuat linker lewat, tetapi kompilasi C++ tetap butuh
header. Keputusan pemilik proyek: **lewati verifikasi Rust dulu**.

Status: kode Rust dan unit test sudah ditulis, belum terkompilasi/terverifikasi
di mesin ini.

### Dokumentasi dan lisensi

- `docs/PLANNING.md` dibuat: visi, keputusan, scope, arsitektur, milestone,
  testing, risiko, referensi.
- `docs/HISTORY.md` dibuat (file ini).
- `README.md` diperbarui untuk proyek Localserver.
- `LICENSE` MIT ditambahkan.
- `.gitignore` ditambah untuk `src-tauri/target` dan folder runtime portable.

### Langkah berikutnya

1. Install workload **Desktop development with C++** (MSVC x64 + Windows SDK),
   lalu jalankan `cargo test`.
2. M1: refactor inti ke `localserver-core`, download manager, supervisi proses
   Nginx/php-cgi/MySQL/PostgreSQL.
3. Verifikasi `npm run tauri dev` di Windows setelah toolchain beres.
