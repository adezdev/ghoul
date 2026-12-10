import {
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { build } from "vite";
import { describe, expect, it } from "vitest";

import { FIXTURE_MARKER } from "./fixture";

function scripts(directory: string): string[] {
  const paths: string[] = [];
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) {
      paths.push(...scripts(path));
    } else if (entry.name.endsWith(".js")) {
      paths.push(path);
    }
  }
  return paths;
}

describe("UI fixture", () => {
  it("is compiled out of a release build", { timeout: 120_000 }, async () => {
    delete process.env.GHOUL_FIXTURE;
    const outDir = mkdtempSync(join(tmpdir(), "ghoul-release-"));
    try {
      await build({
        configFile: fileURLToPath(
          new URL("../../vite.config.ts", import.meta.url),
        ),
        mode: "production",
        logLevel: "silent",
        build: { outDir, emptyOutDir: true },
      });
      const files = scripts(outDir);
      expect(files.length).toBeGreaterThan(0);
      const bundle = files
        .map((file) => readFileSync(file, "utf8"))
        .join("\n");
      expect(bundle).not.toContain(FIXTURE_MARKER);
      expect(bundle).not.toContain("GHOUL_UI_FIXTURE");
    } finally {
      rmSync(outDir, { recursive: true, force: true });
    }
  });
});
