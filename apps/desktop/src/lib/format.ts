import type { LaunchStage } from "./bindings";

export function stageLabel(stage: LaunchStage): string {
  switch (stage) {
    case "resolving":
      return "Checking for updates";
    case "downloading":
      return "Downloading the client";
    case "finishing":
      return "Installing the client";
    case "starting":
      return "Starting the client";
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
