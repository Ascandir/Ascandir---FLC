import { invoke } from "@tauri-apps/api/core";

export interface StoredWorld {
	title: string | null;
	has_cover: boolean;
}

/** Title and cover are those of the world seen last. */
export interface StoredServer extends StoredWorld {
	origin: string;
	/** All worlds seen so far, by the name the server's status uses for them. */
	worlds: Record<string, StoredWorld>;
	files: number;
	bytes: number;
}

const units = ["B", "KB", "MB", "GB", "TB"];

export function formatBytes(bytes: number) {
	const unit = bytes < 1 ? 0 : Math.min(Math.floor(Math.log2(bytes) / 10), units.length - 1);
	const value = bytes / 1024 ** unit;
	const digits = unit > 1 && value < 100 ? 1 : 0;
	return `${value.toLocaleString("de-DE", { maximumFractionDigits: digits })} ${units[unit]}`;
}

class FileCache {
	#servers = $state<StoredServer[]>([]);
	#covers = new Map<string, { title: string | null; url: string }>();

	get servers() {
		return this.#servers;
	}

	readonly bytes = $derived(this.#servers.reduce((sum, server) => sum + server.bytes, 0));

	forUrl(url: string) {
		if (!URL.canParse(url)) return undefined;
		const { origin } = new URL(url);
		return this.#servers.find((server) => server.origin === origin);
	}

	async refresh() {
		this.#servers = await invoke<StoredServer[]>("cache_stats");
	}

	/** The cover picture of a world, or of the one seen last, as an object URL. */
	async cover(origin: string, title: string | null, world?: string) {
		const key = JSON.stringify([origin, world]);
		const known = this.#covers.get(key);
		if (known?.title === title) return known.url;
		const bytes = await invoke<ArrayBuffer>("cache_cover", { origin, world });
		if (!bytes.byteLength) return undefined;
		if (known) URL.revokeObjectURL(known.url);
		const url = URL.createObjectURL(new Blob([bytes]));
		this.#covers.set(key, { title, url });
		return url;
	}

	async openFolder() {
		await invoke("cache_open_folder");
	}

	/** Deletes the files of one server, or of all of them. */
	async clear(origin?: string) {
		await invoke("cache_clear", { origin });
		await this.refresh();
	}

	/** Keeps the numbers current while the window is visible. Returns a function to stop. */
	watch() {
		const refresh = () => {
			if (document.visibilityState === "visible") {
				this.refresh().catch((error: unknown) => console.warn("Failed to read cache:", error));
			}
		};
		refresh();
		const timer = setInterval(refresh, 3000);
		return () => clearInterval(timer);
	}
}

export const cache = new FileCache();
