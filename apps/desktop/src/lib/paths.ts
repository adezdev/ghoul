const DRIVE = /^[a-zA-Z]:[\\/]/;
const UNC = /^\\\\[^\\/]+[\\/][^\\/]+/;

export function isAbsoluteWindowsPath(value: string): boolean {
  return DRIVE.test(value) || UNC.test(value);
}
