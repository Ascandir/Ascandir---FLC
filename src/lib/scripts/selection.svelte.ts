import { nodeservers } from "#lib/scripts/nodeservers.svelte.js";
import { servers } from "#lib/scripts/servers.svelte.js";
import { lastSelected } from "#lib/scripts/settings.svelte.js";

/** What the main area shows: a server, a server on this computer, or the settings. */
class Selection {
	#settings = $state(false);

	readonly server = $derived(
		servers.current.find(({ id }) => id === lastSelected.current) ??
			(nodeservers.current.some(({ id }) => id === lastSelected.current)
				? undefined
				: servers.current[0])
	);

	readonly local = $derived(
		nodeservers.current.find(({ id }) => id === lastSelected.current) ??
			(this.server ? undefined : nodeservers.current[0])
	);

	get settings() {
		return this.#settings;
	}

	isCurrent(id: string) {
		return !this.#settings && (this.server ?? this.local)?.id === id;
	}

	show(id: string) {
		this.#settings = false;
		if (lastSelected.current !== id) lastSelected.current = id;
	}

	showSettings() {
		this.#settings = true;
	}
}

export const selection = new Selection();
