import { PersistedStore, STORE_FILES } from "#lib/scripts/storage.svelte.js";

export interface CacheSettings {
	/** Keep the files of the servers on this computer. */
	enabled: boolean;
	/** Also load files of the world that were not needed yet. */
	world: boolean;
	maxGib: number;
}

export const cacheSettings = new PersistedStore<CacheSettings>(STORE_FILES.settings, "cache", {
	enabled: true,
	world: true,
	maxGib: 20
});

/** The server shown when the app starts. */
export const lastSelected = new PersistedStore<string>(STORE_FILES.settings, "selected", "");
