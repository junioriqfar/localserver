import { render, screen } from "@testing-library/react";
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
});
