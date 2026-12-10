/** @vitest-environment jsdom */
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";

import type { Action } from "../actions";
import Palette from "./Palette.svelte";
import Select from "./Select.svelte";
import SplitButton from "./SplitButton.svelte";
import Switch from "./Switch.svelte";
import Table from "./Table.svelte";

beforeAll(() => {
  Element.prototype.scrollIntoView = vi.fn();
});

afterEach(cleanup);

describe("Switch", () => {
  it("toggles on click and reports the next state", async () => {
    const onchange = vi.fn();
    render(Switch, { checked: false, onchange, ariaLabel: "Presence" });
    const control = screen.getByRole("switch", { name: "Presence" });
    expect(control.getAttribute("aria-checked")).toBe("false");
    await fireEvent.click(control);
    expect(onchange).toHaveBeenCalledWith(true);
  });

  it("activates from the keyboard", async () => {
    const onchange = vi.fn();
    render(Switch, { checked: true, onchange, ariaLabel: "Tray" });
    await fireEvent.keyDown(screen.getByRole("switch"), { key: " " });
    expect(onchange).toHaveBeenCalledWith(false);
  });

  it("does nothing while disabled", async () => {
    const onchange = vi.fn();
    render(Switch, { checked: false, onchange, disabled: true });
    const control = screen.getByRole("switch");
    await fireEvent.click(control);
    await fireEvent.keyDown(control, { key: "Enter" });
    expect(onchange).not.toHaveBeenCalled();
  });
});

describe("Select", () => {
  const options = [
    { value: "light", label: "Light" },
    { value: "dark", label: "Dark" },
    { value: "system", label: "Use system setting" },
  ];

  it("opens, moves with the keyboard and chooses", async () => {
    const onchange = vi.fn();
    render(Select, {
      options,
      value: "light",
      onchange,
      ariaLabel: "Theme",
    });
    const control = screen.getByRole("combobox", { name: "Theme" });
    await fireEvent.click(control);
    expect(screen.getByRole("listbox")).toBeTruthy();
    await fireEvent.keyDown(control, { key: "ArrowDown" });
    await fireEvent.keyDown(control, { key: "Enter" });
    expect(onchange).toHaveBeenCalledWith("dark");
    expect(screen.queryByRole("listbox")).toBeNull();
  });

  it("closes on Escape without choosing", async () => {
    const onchange = vi.fn();
    render(Select, {
      options,
      value: "light",
      onchange,
      ariaLabel: "Theme",
    });
    const control = screen.getByRole("combobox", { name: "Theme" });
    await fireEvent.click(control);
    await fireEvent.keyDown(control, { key: "Escape" });
    expect(onchange).not.toHaveBeenCalled();
    expect(screen.queryByRole("listbox")).toBeNull();
  });
});

describe("Table", () => {
  it("reports a sort request from a column header", async () => {
    const onsort = vi.fn();
    render(Table, {
      caption: "Versions",
      columns: [
        { key: "version", label: "Version" },
        { key: "size", label: "Size", align: "end" },
      ],
      rows: [
        {
          id: "a",
          cells: { version: "0.750.0", size: "2.1 GB" },
        },
      ],
      sortKey: "version",
      sortDirection: "asc",
      onsort,
    });
    const header = screen.getByRole("button", { name: "Version" });
    await fireEvent.click(header);
    expect(onsort).toHaveBeenCalledWith("version");
    expect(
      screen.getByRole("columnheader", { name: "Version" }).getAttribute(
        "aria-sort",
      ),
    ).toBe("ascending");
  });
});

describe("SplitButton", () => {
  it("opens the menu, runs an option and closes", async () => {
    const run = vi.fn();
    render(SplitButton, {
      label: "Launch",
      options: [{ id: "repair", label: "Repair and launch", run }],
      onprimary: vi.fn(),
    });
    const more = screen.getByRole("button", { name: "More launch options" });
    await fireEvent.click(more);
    expect(more.getAttribute("aria-expanded")).toBe("true");
    await fireEvent.click(
      screen.getByRole("menuitem", { name: "Repair and launch" }),
    );
    expect(run).toHaveBeenCalledOnce();
    expect(screen.queryByRole("menu")).toBeNull();
  });
});

describe("Palette", () => {
  const action: Action = {
    id: "launch",
    title: "Launch client",
    detail: "Start the current client.",
    category: "Client",
    icon: "launch",
    shortcut: "Ctrl+L",
    enabled: () => true,
    run: vi.fn(),
  };

  it("runs an action from the keyboard", async () => {
    const onaction = vi.fn();
    const onclose = vi.fn();
    render(Palette, {
      open: true,
      actions: [action],
      onaction,
      onclose,
      onsetting: vi.fn(),
    });
    const input = screen.getByRole("combobox");
    await fireEvent.input(input, { target: { value: "launch" } });
    await fireEvent.keyDown(input, { key: "Enter" });
    expect(onaction).toHaveBeenCalledWith(action);
  });

  it("closes on Escape", async () => {
    const onclose = vi.fn();
    render(Palette, {
      open: true,
      actions: [],
      onaction: vi.fn(),
      onclose,
      onsetting: vi.fn(),
    });
    await fireEvent.keyDown(screen.getByRole("combobox"), { key: "Escape" });
    expect(onclose).toHaveBeenCalledOnce();
  });

  it("navigates to a setting", async () => {
    const onsetting = vi.fn();
    render(Palette, {
      open: true,
      actions: [],
      onaction: vi.fn(),
      onclose: vi.fn(),
      onsetting,
    });
    const input = screen.getByRole("combobox");
    await fireEvent.input(input, { target: { value: "theme" } });
    await fireEvent.keyDown(input, { key: "Enter" });
    expect(onsetting).toHaveBeenCalledWith(
      expect.objectContaining({ id: "setting-theme" }),
    );
  });
});
