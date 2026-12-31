import { open, save } from "@tauri-apps/plugin-dialog";

const JSON_FILTER = [{ name: "JSON", extensions: ["json"] }];
const REPORT_FILTER = [{ name: "Text", extensions: ["txt"] }];

async function chooseOpenFile(filters: { name: string; extensions: string[] }[]): Promise<string | null> {
  const selected = await open({ multiple: false, directory: false, filters });
  return typeof selected === "string" ? selected : null;
}

export function chooseImportFile(): Promise<string | null> {
  return chooseOpenFile(JSON_FILTER);
}

export async function chooseBackupDestination(): Promise<string | null> {
  return save({ defaultPath: "althive-backup.json", filters: JSON_FILTER });
}

export async function chooseDiagnosticsDestination(): Promise<string | null> {
  return save({ defaultPath: "althive-diagnostics.txt", filters: REPORT_FILTER });
}

export async function chooseBackupFolder(): Promise<string | null> {
  const selected = await open({ multiple: false, directory: true });
  return typeof selected === "string" ? selected : null;
}
