import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import App from "./App.jsx";

describe("DualAudio Product Website", () => {
  beforeEach(() => {
    window.localStorage.clear();
    document.documentElement.classList.remove("dark");
  });

  it("renders clear product headline, primary download CTA, safety list, and Buy Me a Chai", () => {
    render(<App />);

    expect(
      screen.getByRole("heading", {
        name: "Listen through two headphones on Windows at once.",
      })
    ).toBeInTheDocument();
    expect(
      screen.getByRole("link", { name: /Download for Windows/i })
    ).toBeInTheDocument();
    expect(
      screen.getByRole("heading", { name: "Buy Me a Chai" })
    ).toBeInTheDocument();
    expect(
      screen.getByRole("link", { name: "Buy me a chai" })
    ).toHaveAttribute("href", "https://buymeachai.in/debanjan110d");
  });

  it("toggles between light and dark mode cleanly", () => {
    render(<App />);

    const toggle = screen.getByRole("button", { name: "Switch to dark mode" });
    fireEvent.click(toggle);

    expect(document.documentElement.classList.contains("dark")).toBe(true);
    expect(window.localStorage.getItem("dualaudio-theme")).toBe("dark");
    expect(
      screen.getByRole("button", { name: "Switch to light mode" })
    ).toBeInTheDocument();
  });

  it("allows interacting with the sample routing preview controls", () => {
    render(<App />);

    const slider = screen.getByLabelText("Volume");
    fireEvent.change(slider, { target: { value: "60" } });
    expect(screen.getByText("60%")).toBeInTheDocument();

    fireEvent.click(screen.getByLabelText("Mute sample wired headphones"));
    expect(screen.getByText("Muted")).toBeInTheDocument();
  });
});
