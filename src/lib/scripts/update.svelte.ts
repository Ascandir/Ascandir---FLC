import { getVersion } from "@tauri-apps/api/app";
import { Channel, invoke } from "@tauri-apps/api/core";

interface Release {
	version: string;
	/** The section of the changelog, in Markdown. */
	notes: string;
	url: string;
	/** Bytes to download. Missing when it has to be installed by hand. */
	size: number | null;
}

type Progress = { step: "loading"; bytes: number } | { step: "installing" };

const SIX_HOURS = 6 * 60 * 60 * 1000;

/** New versions are looked for by itself, but only installed on request. */
class Update {
	version = $state("");
	latest = $state<Release>();
	checking = $state(false);
	/** The last check got an answer. */
	checked = $state(false);
	progress = $state<Progress>();
	error = $state("");

	/** The most important changes, as plain text. */
	readonly notes = $derived(
		(this.latest?.notes ?? "")
			.split("\n")
			.filter((line) => /^[-*] /.test(line))
			.map((line) =>
				line
					.slice(2)
					.replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
					.replace(/\*\*|`/g, "")
			)
	);

	/** Problems are only shown when the user asked. */
	async check(asked = false) {
		if (this.checking || this.progress) return;
		this.checking = true;
		if (asked) this.error = "";
		try {
			this.latest = (await invoke<Release | null>("update_check")) ?? undefined;
			this.checked = true;
			this.error = "";
		} catch (error) {
			this.checked = false;
			if (asked) this.error = String(error);
		}
		this.checking = false;
	}

	/** Ends with the app starting again, unless something goes wrong. */
	async install() {
		if (this.progress) return;
		this.error = "";
		this.progress = { step: "loading", bytes: 0 };
		const progress = new Channel<Progress>((step) => {
			if (this.progress) this.progress = step;
		});
		try {
			if (await invoke<boolean>("update_install", { progress })) return;
		} catch (error) {
			this.error = String(error);
		}
		this.progress = undefined;
	}

	watch() {
		getVersion().then(
			(version) => (this.version = version),
			() => {}
		);
		void this.check();
		const timer = setInterval(() => void this.check(), SIX_HOURS);
		return () => clearInterval(timer);
	}
}

export const update = new Update();
