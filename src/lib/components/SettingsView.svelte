<script lang="ts">
	import { FolderOpenIcon, Trash2Icon, TriangleAlertIcon } from "@lucide/svelte";
	import { openUrl } from "@tauri-apps/plugin-opener";
	import { createConfirm } from "@ui-sdk/svelte/alert-dialog";
	import { Button } from "@ui-sdk/svelte/button";
	import {
		createDialogController,
		Dialog,
		DialogBackdrop,
		DialogClose,
		DialogContent,
		DialogDescription,
		DialogTitle
	} from "@ui-sdk/svelte/dialog";
	import { Switch, SwitchThumb } from "@ui-sdk/svelte/switch";

	import UpdateCard from "#lib/components/UpdateCard.svelte";
	import Alert from "#lib/components/ui/Alert.svelte";
	import ConfirmDelete from "#lib/components/ui/ConfirmDelete.svelte";
	import { cache, formatBytes, type StoredServer } from "#lib/scripts/cache.svelte.js";
	import { detectGraphics } from "#lib/scripts/graphics.js";
	import {
		applyServerList,
		exportServerList,
		importServerList,
		type ImportMode,
		type ServerList
	} from "#lib/scripts/server-list.svelte.js";
	import { servers } from "#lib/scripts/servers.svelte.js";
	import { cacheSettings, type CacheSettings } from "#lib/scripts/settings.svelte.js";
	import { update } from "#lib/scripts/update.svelte.js";

	const LIMITS = [5, 10, 20, 50, 100, 200];
	const KEYS = [
		{ action: "Vollbild ein und aus", key: "F11" },
		{ action: "Vergrößern", key: "+" },
		{ action: "Verkleinern", key: "-" },
		{ action: "Normale Größe", key: "0" }
	];

	const graphics = detectGraphics();
	const confirmClear = createConfirm<{ label: string }>();
	const importer = createDialogController();
	const settings = $derived(cacheSettings.current);

	let imported = $state<ServerList>();
	let error = $state("");

	function change(values: Partial<CacheSettings>) {
		cacheSettings.current = { ...cacheSettings.current, ...values };
	}

	function nameOf({ origin }: StoredServer) {
		const known = servers.current.find(
			({ url }) => URL.canParse(url) && new URL(url).origin === origin
		);
		return known?.label ?? new URL(origin).host;
	}

	async function clear(server: StoredServer) {
		if (await confirmClear({ label: `Dateien von ${nameOf(server)}` })) {
			await cache.clear(server.origin);
		}
	}

	async function exportList() {
		error = "";
		const result = await exportServerList();
		if (!result.success && !("cancelled" in result)) error = result.error;
	}

	async function pickImport() {
		error = "";
		const result = await importServerList();
		if (result.success) {
			imported = result.data;
			importer.open();
		} else if (!("cancelled" in result)) error = result.error;
	}

	function applyImport(mode: ImportMode) {
		if (imported) applyServerList(imported, mode);
		importer.close();
	}
</script>

<div class="settings">
	<h1>Einstellungen</h1>

	<UpdateCard />

	<section aria-labelledby="loading-heading">
		<h2 id="loading-heading">Schneller laden</h2>
		<div class="rows">
			<label class="row">
				<span>
					Dateien auf diesem PC speichern
					<small>
						Karten, Tokens, Musik und Module kommen beim nächsten Mal von deiner Festplatte. Module
						werden bei jedem Anmelden mit dem Server verglichen.
					</small>
				</span>
				<Switch
					checked={settings.enabled}
					onCheckedChange={(enabled) => change({ enabled })}>
					<SwitchThumb />
				</Switch>
			</label>
			<label class="row">
				<span>
					Ganze Welt im Hintergrund laden
					<small>
						Holt auch, was du noch nicht gesehen hast. Beim ersten Mal sind das je nach Welt mehrere
						GB.
					</small>
				</span>
				<Switch
					checked={settings.enabled && settings.world}
					disabled={!settings.enabled}
					onCheckedChange={(world) => change({ world })}>
					<SwitchThumb />
				</Switch>
			</label>
			<label class="row">
				<span>
					Höchstens belegen
					<small>
						Danach weichen zuerst die Dateien, die am längsten nicht gebraucht wurden.
					</small>
				</span>
				<select
					value={settings.maxGib}
					disabled={!settings.enabled}
					onchange={(event) => change({ maxGib: Number(event.currentTarget.value) })}>
					{#each LIMITS as limit (limit)}
						<option value={limit}>{limit} GB</option>
					{/each}
				</select>
			</label>
		</div>
		<p class="note">Gilt ab dem nächsten Beitreten.</p>
	</section>

	<section aria-labelledby="stored-heading">
		<div class="title">
			<h2 id="stored-heading">Gespeicherte Dateien</h2>
			<Button onclick={() => cache.openFolder()}>
				<FolderOpenIcon aria-hidden="true" />
				Ordner öffnen
			</Button>
		</div>
		{#if cache.servers.length}
			<ul class="rows">
				{#each cache.servers as server (server.origin)}
					<li class="row">
						<span>
							{nameOf(server)}
							<small>
								{formatBytes(server.bytes)}, {server.files.toLocaleString("de-DE")}
								{server.files === 1 ? "Datei" : "Dateien"}
							</small>
						</span>
						<Button onclick={() => clear(server)}>
							<Trash2Icon aria-hidden="true" />
							Löschen<span class="sr-only">: {nameOf(server)}</span>
						</Button>
					</li>
				{/each}
			</ul>
		{:else}
			<p class="note">Noch keine. Sie sammeln sich an, sobald du einem Server beigetreten bist.</p>
		{/if}
	</section>

	<section aria-labelledby="list-heading">
		<h2 id="list-heading">Serverliste</h2>
		<div class="rows">
			<div class="row">
				<span>
					Sichern oder übernehmen
					<small
						>Auch Listen aus dem originalen FLC. Die Datei enthält gespeicherte Passwörter.</small>
				</span>
				<div class="pair">
					<Button onclick={pickImport}>Importieren</Button>
					<Button onclick={exportList}>Exportieren</Button>
				</div>
			</div>
		</div>
		{#if error}
			<Alert
				variant="destructive"
				icon={TriangleAlertIcon}>
				{error}
			</Alert>
		{/if}
	</section>

	<section aria-labelledby="game-heading">
		<h2 id="game-heading">Im Foundry-Fenster</h2>
		<dl class="rows">
			{#each KEYS as { action, key } (action)}
				<div class="row slim">
					<dt>{action}</dt>
					<dd><kbd>Strg</kbd> <kbd>{key}</kbd></dd>
				</div>
			{/each}
			<div class="row slim">
				<dt>Grafik</dt>
				<dd class={{ problem: graphics.status !== "hardware" }}>
					{#if graphics.status === "hardware"}
						Grafikkarte wird genutzt
					{:else if graphics.status === "software"}
						Grafikkarte wird nicht genutzt, Foundry läuft langsam
					{:else}
						WebGL fehlt, Foundry funktioniert so nicht
					{/if}
					{#if graphics.renderer}<small>{graphics.renderer}</small>{/if}
				</dd>
			</div>
		</dl>
	</section>

	<section aria-labelledby="version-heading">
		<h2 id="version-heading">Version</h2>
		<div class="rows">
			<div class="row">
				<span>
					Ascandir FLC {update.version}
					<small role="status">
						{#if update.latest}
							Version {update.latest.version} steht bereit, siehe ganz oben.
						{:else if update.checking}
							Sucht nach Updates
						{:else if update.checked}
							Das ist die neueste Version.
						{:else}
							Sucht beim Start und alle 6 Stunden nach Updates.
						{/if}
					</small>
				</span>
				<Button
					disabled={update.checking || !!update.progress}
					onclick={() => update.check(true)}>
					Nach Updates suchen
				</Button>
			</div>
		</div>
		{#if update.error && !update.latest}
			<Alert
				variant="destructive"
				icon={TriangleAlertIcon}>
				{update.error}
			</Alert>
		{/if}
	</section>

	<p class="note about">
		Nach dem Foundry Lightweight Client von phenomen.
		<button
			type="button"
			class="link"
			onclick={() => openUrl("https://github.com/Ascandir/Ascandir---Foundry-Browser")}>
			Projekt auf GitHub
		</button>
	</p>
</div>

<Dialog controller={importer}>
	<DialogBackdrop />
	<DialogContent>
		<div class="heading">
			<DialogTitle>Serverliste übernehmen</DialogTitle>
			<DialogDescription>
				Die Datei enthält {imported?.servers.length ?? 0} Server und {imported?.nodeservers
					.length ?? 0} auf diesem PC. Beim Ersetzen verschwindet deine bisherige Liste.
			</DialogDescription>
		</div>
		<div class="dialog-actions">
			<DialogClose>Abbrechen</DialogClose>
			<Button
				data-variant="destructive"
				onclick={() => applyImport("replace")}>
				Liste ersetzen
			</Button>
			<Button
				data-variant="solid"
				onclick={() => applyImport("append")}>
				Zur Liste hinzufügen
			</Button>
		</div>
	</DialogContent>
</Dialog>

<ConfirmDelete
	confirm={confirmClear}
	description="Beim nächsten Beitreten werden sie wieder vom Server geladen." />

<style>
	.settings {
		display: grid;
		gap: 2.5rem;
		max-width: 46rem;
		padding: 3.5rem 2.5rem 4rem;
	}

	h1 {
		font-family: var(--font-title);
		font-size: 2.25rem;
		font-weight: 500;
		line-height: 1.1;
	}

	h2 {
		font-size: 1.125rem;
		font-weight: 600;
	}

	section {
		display: grid;
		gap: 0.75rem;
	}

	.title {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 1rem;
	}

	.rows {
		border: 1px solid var(--line);
		border-radius: var(--radius-panel);
		background: var(--surface);
	}

	.row {
		display: grid;
		grid-template-columns: 1fr auto;
		align-items: center;
		gap: 2rem;
		min-height: 3.25rem;
		padding: 0.75rem 1rem;

		& + & {
			border-top: 1px solid var(--line);
		}

		&.slim {
			min-height: 2.75rem;
			padding-block: 0.375rem;
		}

		& dd {
			text-align: end;
		}
	}

	small {
		display: block;
		max-width: 58ch;
		color: var(--ink-2);
		font-size: 0.875rem;
		text-wrap: pretty;
	}

	.pair {
		display: flex;
		gap: 0.5rem;
	}

	.problem {
		color: var(--destructive);
	}

	.note {
		color: var(--ink-2);
		font-size: 0.875rem;
	}

	.about {
		padding-top: 1rem;
		border-top: 1px solid var(--line);
	}

	kbd {
		display: inline-grid;
		place-items: center;
		min-width: 1.75rem;
		height: 1.625rem;
		padding-inline: 0.4375rem;
		border: 1px solid var(--line-strong);
		border-radius: 5px;
		background: var(--raised);
		font: inherit;
		font-size: 0.8125rem;
	}

	select {
		height: 2.25rem;
		padding-inline: 0.625rem;
		border: 1px solid var(--line-strong);
		border-radius: var(--radius);
		background: var(--raised);

		& option {
			background: var(--raised);
		}
	}

	.heading {
		display: grid;
		gap: 0.375rem;
	}
</style>
