import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";

const en = {
  "common.appName": "Localserver",
  "common.beta": "Prototype",
  "common.running": "Running",
  "common.stopped": "Stopped",
  "common.starting": "Starting",
  "common.error": "Error",
  "common.start": "Start",
  "common.stop": "Stop",
  "common.add": "Add",
  "common.remove": "Remove",
  "common.open": "Open",
  "common.port": "Port",
  "common.version": "Version",
  "common.path": "Path",
  "common.php": "PHP",
  "common.server": "Server",
  "common.ssl": "SSL",
  "common.enabled": "Enabled",
  "common.disabled": "Disabled",
  "common.license": "License",
  "common.all": "All",
  "common.cancel": "Cancel",
  "common.manage": "Manage",
  "common.viewAll": "View all",
  "common.autostart": "Autostart",
  "nav.workspace": "Workspace",
  "nav.dashboard": "Dashboard",
  "nav.sites": "Sites",
  "nav.services": "Services",
  "nav.databases": "Databases",
  "nav.settings": "Settings",
  "topbar.tray": "Tray active",
  "topbar.environment": "Local dev environment",
  "topbar.language": "Language",
  "dashboard.environment": "Environment",
  "dashboard.title": "Dashboard",
  "dashboard.subtitle": "Local development environment at a glance.",
  "dashboard.runningServices": "Running services",
  "dashboard.runningHint": "of {total} services",
  "dashboard.sites": "Sites",
  "dashboard.sitesHint": "auto virtual hosts",
  "dashboard.phpVersions": "PHP versions",
  "dashboard.phpHint": "ready to download",
  "dashboard.ssl": "Local SSL",
  "dashboard.sslHint": "trusted root CA",
  "dashboard.serviceStatus": "Service status",
  "dashboard.noSites": "No sites yet. Add your first project.",
  "sites.removeTitle": "Remove site?",
  "sites.removeDescription": "{domain} will be removed from your local environment. Files in {path} are not deleted.",
  "sites.removeConfirm": "Remove site",
  "sites.title": "Sites",
  "sites.subtitle": "Every folder in wwwroot becomes a .test virtual host.",
  "sites.addTitle": "Add a site",
  "sites.addDescription": "Register a project folder and map it to a local domain.",
  "sites.namePlaceholder": "my-project",
  "sites.add": "Add site",
  "sites.empty": "No sites yet.",
  "sites.domain": "Domain",
  "sites.open": "Open in browser",
  "sites.remove": "Remove site",
  "sites.invalid": "Use letters, numbers, dash, or underscore only.",
  "sites.duplicate": "A site with that name already exists.",
  "sites.sslOn": "HTTPS",
  "services.title": "Services",
  "services.subtitle": "Supervise PHP, databases, and web servers.",
  "services.routingNote": "Nginx handles ports 80/443 and proxies Apache sites internally on port 8080.",
  "services.noMatch": "No services match this filter.",
  "services.tabRuntime": "Runtime",
  "services.tabComponents": "Components",
  "services.stackTitle": "Stack components",
  "services.stackSubtitle": "Optional tools that plug into your local stack.",
  "services.stackLoading": "Loading stack catalog…",
  "services.stackError": "Could not load the stack catalog.",
  "services.stackEmpty": "No components are available yet.",
  "services.stackRetry": "Try again",
  "services.adminerDescription": "Lightweight database client for MySQL and PostgreSQL.",
  "services.nginxDescription": "Reverse proxy for ports 80 and 443.",
  "services.apacheDescription": "Apache web server for .htaccess projects.",
  "services.mysqlDescription": "MySQL 8.4 LTS server binaries.",
  "services.postgresDescription": "PostgreSQL 18 server binaries.",
  "services.phpDescription": "NTS PHP runtime for Nginx and php-cgi.",
  "services.size": "Size",
  "services.installed": "Installed",
  "services.install": "Install",
  "services.installing": "Installing",
  "services.installSuccess": "{name} installed successfully.",
  "services.installError": "Installation failed. Please try again.",
  "services.downloadProgress": "{downloaded} of {total}",
  "services.percent": "{percent}%",
  "services.moreComing": "The full v1 stack catalog is available. Database initialization and service controls are next.",
  "databases.title": "Databases",
  "databases.subtitle": "MySQL and PostgreSQL run side by side on custom ports.",
  "databases.openAdminer": "Open Adminer",
  "databases.adminerSoon": "Adminer integration is planned next.",
  "databases.mysqlTitle": "MySQL",
  "databases.mysqlDescription": "Default engine for PHP projects and WordPress.",
  "databases.postgresTitle": "PostgreSQL",
  "databases.postgresDescription": "Full parity: start, stop, databases, and users.",
  "databases.dataDir": "Data directory",
  "databases.loading": "Loading database status…",
  "databases.loadError": "Could not load the database status.",
  "databases.retry": "Try again",
  "databases.statusNotInstalled": "Not installed",
  "databases.statusInstalled": "Installed",
  "databases.statusInitialized": "Initialized",
  "databases.initialize": "Initialize data",
  "databases.initializing": "Initializing…",
  "databases.initializeHint": "Creates the data directory and generates local credentials.",
  "databases.initializeError": "Could not initialize the data directory. Please try again.",
  "databases.notInstalledNote": "Install {name} from Services → Components first.",
  "databases.credentials": "Local credentials",
  "databases.username": "Username",
  "databases.password": "Password",
  "databases.showPassword": "Show password",
  "databases.hidePassword": "Hide password",
  "databases.credentialsNote": "Credentials are stored locally in data/.",
  "sidebar.localStack": "Local stack",
  "settings.title": "Settings",
  "settings.subtitle": "Preferences and runtime configuration.",
  "settings.appearance": "Appearance",
  "settings.appearanceDescription": "Theme and language preferences for the interface.",
  "settings.application": "Application",
  "settings.theme": "Theme",
  "settings.light": "Light",
  "settings.dark": "Dark",
  "settings.darkMode": "Dark mode",
  "settings.darkModeHint": "Switch between the light and dark appearance.",
  "settings.languageHint": "The interface language is saved automatically.",
  "settings.language": "Language",
  "settings.languageId": "Bahasa Indonesia",
  "settings.languageEn": "English",
  "settings.runtime": "Runtime",
  "settings.httpPort": "HTTP port",
  "settings.httpsPort": "HTTPS port",
  "settings.tld": "Local TLD",
  "settings.dataDir": "Data directory",
  "settings.readonlyNote": "Runtime values are read-only in this prototype.",
  "settings.about": "About",
  "settings.version": "Version",
  "settings.trayNote": "Closing the window keeps services running in the tray.",
  "errors.generic": "Something went wrong. Please try again.",
} as const;

export type TranslationKey = keyof typeof en;

const id: Record<TranslationKey, string> = {
  "common.appName": "Localserver",
  "common.beta": "Prototipe",
  "common.running": "Berjalan",
  "common.stopped": "Berhenti",
  "common.starting": "Memulai",
  "common.error": "Error",
  "common.start": "Mulai",
  "common.stop": "Hentikan",
  "common.add": "Tambah",
  "common.remove": "Hapus",
  "common.open": "Buka",
  "common.port": "Port",
  "common.version": "Versi",
  "common.path": "Path",
  "common.php": "PHP",
  "common.server": "Server",
  "common.ssl": "SSL",
  "common.enabled": "Aktif",
  "common.disabled": "Nonaktif",
  "common.license": "Lisensi",
  "common.all": "Semua",
  "common.cancel": "Batal",
  "common.manage": "Kelola",
  "common.viewAll": "Lihat semua",
  "common.autostart": "Mulai otomatis",
  "nav.workspace": "Ruang kerja",
  "nav.dashboard": "Dasbor",
  "nav.sites": "Situs",
  "nav.services": "Layanan",
  "nav.databases": "Database",
  "nav.settings": "Pengaturan",
  "topbar.tray": "Tray aktif",
  "topbar.environment": "Lingkungan dev lokal",
  "topbar.language": "Bahasa",
  "dashboard.environment": "Lingkungan",
  "dashboard.title": "Dasbor",
  "dashboard.subtitle": "Ringkasan lingkungan pengembangan lokal.",
  "dashboard.runningServices": "Layanan berjalan",
  "dashboard.runningHint": "dari {total} layanan",
  "dashboard.sites": "Situs",
  "dashboard.sitesHint": "virtual host otomatis",
  "dashboard.phpVersions": "Versi PHP",
  "dashboard.phpHint": "siap diunduh",
  "dashboard.ssl": "SSL lokal",
  "dashboard.sslHint": "root CA terpercaya",
  "dashboard.serviceStatus": "Status layanan",
  "dashboard.noSites": "Belum ada situs. Tambahkan project pertamamu.",
  "sites.removeTitle": "Hapus situs?",
  "sites.removeDescription": "{domain} akan dihapus dari lingkungan lokal. File di {path} tidak dihapus.",
  "sites.removeConfirm": "Hapus situs",
  "sites.title": "Situs",
  "sites.subtitle": "Setiap folder di wwwroot menjadi virtual host .test.",
  "sites.addTitle": "Tambah situs",
  "sites.addDescription": "Daftarkan folder project dan petakan ke domain lokal.",
  "sites.namePlaceholder": "project-saya",
  "sites.add": "Tambah situs",
  "sites.empty": "Belum ada situs.",
  "sites.domain": "Domain",
  "sites.open": "Buka di browser",
  "sites.remove": "Hapus situs",
  "sites.invalid": "Gunakan huruf, angka, tanda hubung, atau garis bawah.",
  "sites.duplicate": "Situs dengan nama itu sudah ada.",
  "sites.sslOn": "HTTPS",
  "services.title": "Layanan",
  "services.subtitle": "Kelola PHP, database, dan web server.",
  "services.routingNote": "Nginx menangani port 80/443 dan mem-proxy situs Apache secara internal di port 8080.",
  "services.noMatch": "Tidak ada layanan yang cocok dengan filter ini.",
  "services.tabRuntime": "Runtime",
  "services.tabComponents": "Komponen",
  "services.stackTitle": "Komponen stack",
  "services.stackSubtitle": "Komponen opsional yang melengkapi stack lokalmu.",
  "services.stackLoading": "Memuat katalog stack…",
  "services.stackError": "Katalog stack gagal dimuat.",
  "services.stackEmpty": "Belum ada komponen yang tersedia.",
  "services.stackRetry": "Coba lagi",
  "services.adminerDescription": "Klien database ringan untuk MySQL dan PostgreSQL.",
  "services.nginxDescription": "Reverse proxy untuk port 80 dan 443.",
  "services.apacheDescription": "Web server Apache untuk project dengan .htaccess.",
  "services.mysqlDescription": "Binary server MySQL 8.4 LTS.",
  "services.postgresDescription": "Binary server PostgreSQL 18.",
  "services.phpDescription": "Runtime PHP NTS untuk Nginx dan php-cgi.",
  "services.size": "Ukuran",
  "services.installed": "Terpasang",
  "services.install": "Pasang",
  "services.installing": "Memasang",
  "services.installSuccess": "{name} berhasil dipasang.",
  "services.installError": "Pemasangan gagal. Silakan coba lagi.",
  "services.downloadProgress": "{downloaded} dari {total}",
  "services.percent": "{percent}%",
  "services.moreComing": "Seluruh komponen inti v1 tersedia. Inisialisasi database dan kontrol service menyusul.",
  "databases.title": "Database",
  "databases.subtitle": "MySQL dan PostgreSQL berjalan berdampingan di port kustom.",
  "databases.openAdminer": "Buka Adminer",
  "databases.adminerSoon": "Integrasi Adminer direncanakan berikutnya.",
  "databases.mysqlTitle": "MySQL",
  "databases.mysqlDescription": "Engine default untuk project PHP dan WordPress.",
  "databases.postgresTitle": "PostgreSQL",
  "databases.postgresDescription": "Dukungan penuh: start, stop, database, dan user.",
  "databases.dataDir": "Direktori data",
  "databases.loading": "Memuat status database…",
  "databases.loadError": "Status database gagal dimuat.",
  "databases.retry": "Coba lagi",
  "databases.statusNotInstalled": "Belum terpasang",
  "databases.statusInstalled": "Terpasang",
  "databases.statusInitialized": "Terinisialisasi",
  "databases.initialize": "Inisialisasi data",
  "databases.initializing": "Menginisialisasi…",
  "databases.initializeHint": "Membuat direktori data dan menghasilkan kredensial lokal.",
  "databases.initializeError": "Gagal menginisialisasi direktori data. Silakan coba lagi.",
  "databases.notInstalledNote": "Pasang {name} dari Layanan → Komponen terlebih dahulu.",
  "databases.credentials": "Kredensial lokal",
  "databases.username": "Nama pengguna",
  "databases.password": "Kata sandi",
  "databases.showPassword": "Tampilkan kata sandi",
  "databases.hidePassword": "Sembunyikan kata sandi",
  "databases.credentialsNote": "Kredensial disimpan secara lokal di data/.",
  "sidebar.localStack": "Stack lokal",
  "settings.title": "Pengaturan",
  "settings.subtitle": "Preferensi dan konfigurasi runtime.",
  "settings.appearance": "Tampilan",
  "settings.appearanceDescription": "Preferensi tema dan bahasa untuk antarmuka.",
  "settings.application": "Aplikasi",
  "settings.theme": "Tema",
  "settings.light": "Terang",
  "settings.dark": "Gelap",
  "settings.darkMode": "Mode gelap",
  "settings.darkModeHint": "Beralih antara tampilan terang dan gelap.",
  "settings.languageHint": "Bahasa antarmuka disimpan otomatis.",
  "settings.language": "Bahasa",
  "settings.languageId": "Bahasa Indonesia",
  "settings.languageEn": "English",
  "settings.runtime": "Runtime",
  "settings.httpPort": "Port HTTP",
  "settings.httpsPort": "Port HTTPS",
  "settings.tld": "TLD lokal",
  "settings.dataDir": "Direktori data",
  "settings.readonlyNote": "Nilai runtime hanya-baca pada prototipe ini.",
  "settings.about": "Tentang",
  "settings.version": "Versi",
  "settings.trayNote": "Menutup jendela membuat layanan tetap berjalan di tray.",
  "errors.generic": "Terjadi kesalahan. Silakan coba lagi.",
};

export type Language = "id" | "en";

export const translations = { en, id };

export function translate(
  language: Language,
  key: TranslationKey,
  params?: Record<string, string | number>,
): string {
  const template = translations[language][key] ?? key;
  return template.replace(/\{(\w+)\}/g, (match, token: string) => {
    const value = params?.[token];
    return value === undefined ? match : String(value);
  });
}

export type Translate = (
  key: TranslationKey,
  params?: Record<string, string | number>,
) => string;

interface LanguageContextValue {
  language: Language;
  setLanguage: (language: Language) => void;
  t: Translate;
}

const LanguageContext = createContext<LanguageContextValue | null>(null);

const STORAGE_KEY = "localserver.language";

function getInitialLanguage(): Language {
  if (typeof window === "undefined") {
    return "id";
  }
  try {
    return window.localStorage.getItem(STORAGE_KEY) === "en" ? "en" : "id";
  } catch {
    return "id";
  }
}

export function LanguageProvider({ children }: { children: ReactNode }) {
  const [language, setLanguage] = useState<Language>(getInitialLanguage);

  useEffect(() => {
    try {
      window.localStorage.setItem(STORAGE_KEY, language);
    } catch {
      return;
    }
    document.documentElement.lang = language;
  }, [language]);

  const t = useCallback<Translate>(
    (key, params) => translate(language, key, params),
    [language],
  );

  const value = useMemo<LanguageContextValue>(
    () => ({ language, setLanguage, t }),
    [language, t],
  );

  return (
    <LanguageContext.Provider value={value}>{children}</LanguageContext.Provider>
  );
}

export function useI18n(): LanguageContextValue {
  const context = useContext(LanguageContext);
  if (!context) {
    throw new Error("useI18n must be used inside LanguageProvider");
  }
  return context;
}
