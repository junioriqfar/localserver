import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import App from "@/App";
import { LanguageProvider } from "@/lib/i18n";
import { ThemeProvider } from "@/lib/theme";

function renderApp() {
  return render(
    <ThemeProvider>
      <LanguageProvider>
        <App />
      </LanguageProvider>
    </ThemeProvider>,
  );
}

describe("App", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  it("renders the dashboard snapshot", async () => {
    renderApp();

    expect(
      await screen.findByRole("heading", { level: 1, name: "Dasbor" }),
    ).toBeInTheDocument();
    expect(await screen.findByText("Layanan berjalan")).toBeInTheDocument();
    expect(await screen.findByText("welcome.test")).toBeInTheDocument();
  });

  it("switches the interface language from the top bar", async () => {
    const user = userEvent.setup();
    renderApp();

    await screen.findByRole("heading", { level: 1, name: "Dasbor" });
    await user.click(screen.getByRole("button", { name: "Bahasa" }));
    await user.click(
      await screen.findByRole("menuitemradio", { name: "English" }),
    );

    expect(
      await screen.findByRole("heading", { level: 1, name: "Dashboard" }),
    ).toBeInTheDocument();
  });

  it("adds a site using the shadcn select controls", async () => {
    const user = userEvent.setup();
    renderApp();

    await screen.findByRole("heading", { level: 1, name: "Dasbor" });
    await user.click(screen.getByRole("button", { name: "Situs" }));

    expect(
      await screen.findByRole("heading", { level: 1, name: "Situs" }),
    ).toBeInTheDocument();

    await user.click(screen.getByLabelText("PHP"));
    await user.click(
      await screen.findByRole("option", { name: "PHP 8.2" }),
    );

    await user.type(screen.getByLabelText("Domain"), "portfolio");
    await user.click(screen.getByRole("button", { name: "Tambah situs" }));

    expect(await screen.findByText("portfolio.test")).toBeInTheDocument();
    expect(screen.getAllByText("PHP 8.2").length).toBeGreaterThan(1);
  });

  it("installs Adminer from the stack components tab", async () => {
    const user = userEvent.setup();
    renderApp();

    await screen.findByRole("heading", { level: 1, name: "Dasbor" });
    await user.click(screen.getByRole("button", { name: "Layanan" }));

    expect(
      await screen.findByRole("heading", { level: 1, name: "Layanan" }),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("tab", { name: "Komponen" }));

    expect(await screen.findByText("Adminer")).toBeInTheDocument();
    expect(screen.getByText(/6\.3\.2/)).toBeInTheDocument();
    expect(screen.getByText("Nginx")).toBeInTheDocument();
    expect(screen.getByText(/1\.30\.8/)).toBeInTheDocument();
    expect(screen.getByText("Apache")).toBeInTheDocument();
    expect(screen.getByText(/2\.4\.71/)).toBeInTheDocument();
    expect(screen.getByText("MySQL")).toBeInTheDocument();
    expect(screen.getByText(/8\.4\.13\.1/)).toBeInTheDocument();
    expect(screen.getByText("PostgreSQL")).toBeInTheDocument();
    expect(screen.getByText(/18\.7/)).toBeInTheDocument();
    expect(screen.getAllByText("PHP").length).toBeGreaterThanOrEqual(3);
    expect(screen.getByText(/8\.4\.28/)).toBeInTheDocument();

    const installButton = await screen.findByRole("button", {
      name: "Pasang Adminer 6.3.2",
    });
    await user.click(installButton);

    const installedButton = await screen.findByRole("button", {
      name: "Terpasang Adminer 6.3.2",
    });
    expect(installedButton).toBeDisabled();
    expect(
      await screen.findByText("Adminer berhasil dipasang."),
    ).toBeInTheDocument();
  });

  it("initializes MySQL and reveals the generated local credentials", async () => {
    const user = userEvent.setup();
    renderApp();

    await screen.findByRole("heading", { level: 1, name: "Dasbor" });
    await user.click(screen.getByRole("button", { name: "Database" }));

    expect(
      await screen.findByRole("heading", { level: 1, name: "Database" }),
    ).toBeInTheDocument();

    expect(await screen.findByText(/8.4.13.1/)).toBeInTheDocument();
    expect(screen.getByText(/18.7/)).toBeInTheDocument();
    expect(screen.getAllByText("Terpasang")).toHaveLength(2);

    await user.click(
      await screen.findByRole("button", { name: "Inisialisasi data MySQL" }),
    );

    const password = await screen.findByLabelText("Kata sandi MySQL");
    expect(password).toHaveAttribute("type", "password");
    expect(await screen.findByDisplayValue("root")).toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: "Tampilkan kata sandi MySQL" }),
    );

    expect(password).toHaveAttribute("type", "text");
    expect(
      screen.getByDisplayValue("localserver-mysql-demo"),
    ).toBeInTheDocument();
    expect(screen.getByText("Terinisialisasi")).toBeInTheDocument();
  });

  it("starts, logs, stops, and re-ports PostgreSQL", async () => {
    const user = userEvent.setup();
    renderApp();

    await screen.findByRole("heading", { level: 1, name: "Dasbor" });
    await user.click(screen.getByRole("button", { name: "Database" }));

    expect(
      await screen.findByRole("heading", { level: 1, name: "Database" }),
    ).toBeInTheDocument();

    await user.click(
      await screen.findByRole("button", {
        name: "Inisialisasi data PostgreSQL",
      }),
    );

    expect(await screen.findByDisplayValue("postgres")).toBeInTheDocument();

    await user.click(
      await screen.findByRole("button", {
        name: "Mulai layanan PostgreSQL",
      }),
    );

    expect(await screen.findByText("PID 4242")).toBeInTheDocument();

    await user.click(
      await screen.findByRole("button", { name: "Lihat log PostgreSQL" }),
    );

    expect(await screen.findByText(/demo log/i)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Tutup" }));

    await user.click(
      await screen.findByRole("button", {
        name: "Hentikan layanan PostgreSQL",
      }),
    );

    await waitFor(() =>
      expect(screen.queryByText("PID 4242")).not.toBeInTheDocument(),
    );

    await user.click(
      await screen.findByRole("button", { name: "Ubah port PostgreSQL" }),
    );

    const portInput = screen.getByLabelText("Port");
    await user.clear(portInput);
    await user.type(portInput, "5433");
    await user.click(screen.getByRole("button", { name: "Simpan" }));

    expect((await screen.findAllByText("5433")).length).toBeGreaterThan(0);
  });

  it("provisions a PostgreSQL database and reveals its generated password", async () => {
    const user = userEvent.setup();
    renderApp();

    await screen.findByRole("heading", { level: 1, name: "Dasbor" });
    await user.click(screen.getByRole("button", { name: "Database" }));

    expect(
      await screen.findByRole("heading", { level: 1, name: "Database" }),
    ).toBeInTheDocument();
    expect(
      (await screen.findAllByText("Database terprovision")).length,
    ).toBeGreaterThan(0);

    const stopButton = screen.queryByRole("button", {
      name: "Hentikan layanan PostgreSQL",
    });
    if (!stopButton) {
      const startButton = screen.queryByRole("button", {
        name: "Mulai layanan PostgreSQL",
      });
      if (!startButton) {
        await user.click(
          await screen.findByRole("button", {
            name: "Inisialisasi data PostgreSQL",
          }),
        );
      }
      await user.click(
        await screen.findByRole("button", {
          name: "Mulai layanan PostgreSQL",
        }),
      );
    }

    const databaseInput = await screen.findByLabelText(
      "Nama database PostgreSQL",
    );
    await waitFor(() => expect(databaseInput).toBeEnabled());

    await user.type(databaseInput, "app_db");
    await user.click(
      screen.getByRole("button", { name: "Buat database PostgreSQL" }),
    );

    expect(
      await screen.findByText("Database app_db berhasil dibuat."),
    ).toBeInTheDocument();
    expect(await screen.findByDisplayValue("app_db")).toBeInTheDocument();

    const password = screen.getByLabelText("Kata sandi app_db");
    expect(password).toHaveAttribute("type", "password");
    expect(password).toHaveValue("demo-app_db-postgres");

    await user.click(
      screen.getByRole("button", { name: "Tampilkan kata sandi app_db" }),
    );

    expect(password).toHaveAttribute("type", "text");
    expect(password).toHaveValue("demo-app_db-postgres");
  });

  it("starts, logs, and stops Nginx from the web stack tab", async () => {
    const user = userEvent.setup();
    renderApp();

    await screen.findByRole("heading", { level: 1, name: "Dasbor" });
    await user.click(screen.getByRole("button", { name: "Layanan" }));

    expect(await screen.findByRole("tab", { name: "Web Stack" })).toBeInTheDocument();

    await user.click(
      await screen.findByRole("button", { name: "Mulai Nginx" }),
    );

    expect(await screen.findByText("Berjalan")).toBeInTheDocument();
    expect(await screen.findByText("PID 6101")).toBeInTheDocument();

    await user.click(
      await screen.findByRole("button", { name: "Lihat log Nginx" }),
    );

    expect(await screen.findByText(/demo log/i)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Tutup" }));

    await user.click(
      await screen.findByRole("button", { name: "Hentikan Nginx" }),
    );

    await waitFor(() =>
      expect(screen.queryByText("PID 6101")).not.toBeInTheDocument(),
    );
  });

  it("updates and persists the web stack ports", async () => {
    const user = userEvent.setup();
    renderApp();

    await screen.findByRole("heading", { level: 1, name: "Dasbor" });
    await user.click(screen.getByRole("button", { name: "Layanan" }));

    const httpInput = await screen.findByLabelText("Nginx HTTP");
    const apacheInput = screen.getByLabelText("Apache internal");

    await user.clear(httpInput);
    await user.type(httpInput, "8090");
    await user.clear(apacheInput);
    await user.type(apacheInput, "8091");
    const saveButton = screen.getByRole("button", { name: "Simpan port" });
    await waitFor(() => expect(saveButton).toBeEnabled());
    await user.click(saveButton);

    expect(
      await screen.findByText("Port web berhasil diperbarui.", undefined, {
        timeout: 3000,
      }),
    ).toBeInTheDocument();
    expect(screen.getByLabelText("Nginx HTTP")).toHaveValue(8090);
    expect(screen.getByLabelText("Nginx HTTPS")).toHaveValue(8443);
    expect(screen.getByLabelText("Apache internal")).toHaveValue(8091);
  });
});
