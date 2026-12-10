import fs from "node:fs";
import path from "node:path";
import {
  BUILTIN_PROFILES,
  parseThemeProfileJson,
  resolveRenderOptions as resolveCoreRenderOptions,
  resolveThemeProfile as resolveCoreThemeProfile,
  type RenderOptions,
  type ThemeProfile,
} from "../core/profiles.ts";

export function resolveThemeProfile(spec: string | ThemeProfile | undefined): ThemeProfile | undefined {
  if (!spec || typeof spec !== "string") return resolveCoreThemeProfile(spec);
  const key = spec.trim();
  if (!key || key === "default" || key in BUILTIN_PROFILES) {
    return resolveCoreThemeProfile(key);
  }
  const looksLikePath = key.endsWith(".json") || key.includes("/") || key.includes("\\");
  if (!looksLikePath || !fs.existsSync(key)) {
    throw new Error(
      `Unknown theme profile "${key}". Use one of [${Object.keys(BUILTIN_PROFILES).join(", ")}] or a path to a .json profile file.`,
    );
  }
  const abs = path.resolve(key);
  return parseThemeProfileJson(fs.readFileSync(abs, "utf8"), abs);
}

export function resolveNodeRenderOptions(options?: RenderOptions) {
  const profile = options?.profile !== undefined ? resolveThemeProfile(options.profile) : undefined;
  return resolveCoreRenderOptions(profile !== undefined ? { ...options, profile } : options);
}
