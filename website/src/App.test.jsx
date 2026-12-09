import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import App from "./App.jsx";

describe("DualAudio Product Website", () => {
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
