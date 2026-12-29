import { SvelteMap } from "svelte/reactivity";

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
		const online = Boolean(answer?.partner || answer?.version);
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
		return () => {
			clearInterval(timer);
			document.removeEventListener("visibilitychange", refresh);
		};
	}
}

export const statuses = new Statuses();
