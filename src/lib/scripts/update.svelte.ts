import { getVersion } from "@tauri-apps/api/app";

const LATEST = "https://api.github.com/repos/Ascandir/Ascandir---FLC/releases/latest";

/** Tells whether GitHub has a newer version. It is only announced, never installed by itself. */
class Update {
	version = $state("");
	latest = $state<{ version: string; url: string }>();

	async check() {
		this.version = await getVersion();
		try {
			const response = await fetch(LATEST);
			if (!response.ok) return;
			const release: { tag_name: string; html_url: string } = await response.json();
			const version = release.tag_name.replace(/^v/, "");
			if (version.localeCompare(this.version, "en", { numeric: true }) > 0) {
				this.latest = { version, url: release.html_url };
			}
		} catch {
			// Offline: there is simply nothing to announce.
		}
	}
}

export const update = new Update();
