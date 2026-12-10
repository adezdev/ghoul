import type { LaunchStage } from "./bindings";

export type LogLevel = "all" | "debug" | "info" | "warn" | "error";

export function stageLabel(stage: LaunchStage): string {
  switch (stage) {
    case "resolving":
      return "Checking for updates";
    case "downloading":
      return "Downloading";
    case "finishing":
      return "Installing";
    case "starting":
      return "Starting Roblox";
    default:
      return "Working";
  }
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return "0 MB";
  }
  const megabytes = bytes / (1024 * 1024);
  if (megabytes >= 1024) {
    return `${(megabytes / 1024).toFixed(1)} GB`;
  }
  if (megabytes >= 10) {
    return `${Math.round(megabytes)} MB`;
  }
  return `${megabytes.toFixed(1)} MB`;
}

export function formatSpeed(bytesPerSecond: number): string {
  if (!Number.isFinite(bytesPerSecond) || bytesPerSecond <= 0) {
    return "0 MB/s";
  }
  const megabytes = bytesPerSecond / (1024 * 1024);
  if (megabytes >= 10) {
    return `${Math.round(megabytes)} MB/s`;
  }
  return `${megabytes.toFixed(1)} MB/s`;
}

export function formatDuration(startedAt: number | null, now: number): string {
  if (startedAt === null) {
    return "0:00";
  }
  const seconds = Math.max(0, Math.floor((now - startedAt) / 1000));
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const rest = seconds % 60;
  const pad = (value: number) => value.toString().padStart(2, "0");
  if (hours > 0) {
    return `${hours}:${pad(minutes)}:${pad(rest)}`;
  }
  return `${minutes}:${pad(rest)}`;
}

export function formatDateTime(milliseconds: number | null): string {
  if (!milliseconds) {
    return "Never";
  }
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(milliseconds));
}

export function formatRelative(
  milliseconds: number | null,
  now = Date.now(),
): string {
  if (!milliseconds) {
    return "Not checked";
  }
  const seconds = Math.max(0, Math.floor((now - milliseconds) / 1000));
  if (seconds < 60) {
    return "Just now";
  }
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) {
    return `${minutes} min ago`;
  }
  const hours = Math.floor(minutes / 60);
  if (hours < 24) {
    return `${hours} h ago`;
  }
  return formatDateTime(milliseconds);
}

export function logLevel(line: string): Exclude<LogLevel, "all"> | null {
  const match = /\b(DEBUG|INFO|WARN|ERROR)\b/.exec(line);
  if (!match?.[1]) {
    return null;
  }
  return match[1].toLowerCase() as Exclude<LogLevel, "all">;
}

export function filterLines(
  lines: string[],
  level: LogLevel,
  query: string,
): string[] {
  const text = query.trim().toLowerCase();
  return lines.filter((line) => {
    if (level !== "all" && logLevel(line) !== level) {
      return false;
    }
    return text.length === 0 || line.toLowerCase().includes(text);
  });
}
