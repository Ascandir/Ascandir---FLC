import { SvelteMap } from "svelte/reactivity";

import { cache } from "#lib/scripts/cache.svelte.js";
import { getServerStatus, servers, type ServerStatus } from "#lib/scripts/servers.svelte.js";

export type Reachability = "checking" | "online" | "login" | "offline";

interface Known {
	reachability: Reachability;
	details?: ServerStatus;
}

const SYSTEMS: Record<string, string> = {
	dnd5e: "D&D 5e",
	pf1: "Pathfinder 1e",
	pf2e: "Pathfinder 2e",
	sf2e: "Starfinder 2e",
	swade: "Savage Worlds",
	dsa5: "Das Schwarze Auge 5",
	CoC7: "Cthulhu"
};

/** The name players use for a game system, as far as it is known. */
export function systemName(id: string) {
	return SYSTEMS[id] ?? id;
}

/** Whether the servers answer, and what they say about themselves. */
class Statuses {
	#known = new SvelteMap<string, Known>();

	of(url: string): Known {
		return this.#known.get(url) ?? { reachability: "checking" };
	}

	async check(url: string) {
		let answer: ServerStatus | "login" | undefined;
		try {
			answer = await getServerStatus(url);
		} catch {
			// Not reachable.
		}
		if (answer === "login") {
			this.#known.set(url, { reachability: "login" });
			return;
		}
		const online = Boolean(answer?.partner || answer?.version || answer?.active !== undefined);
		this.#known.set(url, { reachability: online ? "online" : "offline", details: answer });
	}

	/** Checks all servers regularly while the window is visible. Returns a function to stop. */
	watch() {
		const refresh = () => {
			if (document.visibilityState !== "visible") return;
			for (const { url } of servers.current) void this.check(url);
		};
		void servers.ready.then(refresh);
		const timer = setInterval(refresh, 30_000);
		document.addEventListener("visibilitychange", refresh);
		// Coming back from the Foundry window, where the world may have been changed.
		window.addEventListener("focus", refresh);
		return () => {
			clearInterval(timer);
			document.removeEventListener("visibilitychange", refresh);
			window.removeEventListener("focus", refresh);
		};
	}
}

export const statuses = new Statuses();

interface World {
	/** The name used in the server's status. */
	id?: string;
	/** Missing until the world was opened with FLC once. */
	title?: string;
	hasCover: boolean;
}

/**
 * The world running on a server right now. As long as the server doesn't say, it is the one seen
 * last. Undefined if none is running.
 */
export function worldOf(url: string): World | undefined {
	const stored = cache.forUrl(url);
	const { reachability, details } = statuses.of(url);
	if (reachability === "online" && !details?.partner) {
		const id = details?.world;
		if (id) {
			const world = stored?.worlds[id];
			return { id, title: world?.title ?? undefined, hasCover: world?.has_cover ?? false };
		}
		if (details?.active === false) return undefined;
	}
	return { title: stored?.title ?? undefined, hasCover: stored?.has_cover ?? false };
}
