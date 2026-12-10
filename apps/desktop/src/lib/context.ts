import type { AppStore } from "./app.svelte";
import type { Action, ActionId, PageId } from "./actions";
import type { SettingEntry } from "./settings";

export interface AppContext {
  app: AppStore;
  actions: Record<ActionId, Action>;
  go: (page: PageId) => void;
  openPalette: () => void;
  goSetting: (entry: SettingEntry) => void;
}

export const CONTEXT = Symbol("ghoul");
