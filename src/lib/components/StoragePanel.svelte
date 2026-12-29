<script lang="ts">
	import { onMount } from "svelte";
	import { FolderOpenIcon, Trash2Icon } from "@lucide/svelte";
	import { createConfirm } from "@ui-sdk/svelte/alert-dialog";
	import { Button } from "@ui-sdk/svelte/button";
	import { Switch, SwitchThumb } from "@ui-sdk/svelte/switch";

	import ConfirmDelete from "#lib/components/ui/ConfirmDelete.svelte";
	import EmptyState from "#lib/components/ui/EmptyState.svelte";
	import Tip from "#lib/components/ui/Tip.svelte";
	import { cache, formatBytes, type StoredServer } from "#lib/scripts/cache.svelte.js";
	import { servers } from "#lib/scripts/servers.svelte.js";
	import { cacheSettings, type CacheSettings } from "#lib/scripts/settings.svelte.js";

	const LIMITS = [5, 10, 20, 50, 100, 200];

	const confirmClear = createConfirm<{ label: string }>();
	const settings = $derived(cacheSettings.current);

	onMount(() => cache.watch());

	function change(values: Partial<CacheSettings>) {
		cacheSettings.current = { ...cacheSettings.current, ...values };
	}

	function nameOf({ origin }: StoredServer) {
		const known = servers.current.find(
			({ url }) => URL.canParse(url) && new URL(url).origin === origin
		);
		return known?.label ?? new URL(origin).host;
	}

	async function clear(server?: StoredServer) {
		const label = server ? `Dateien von ${nameOf(server)}` : "Alle gespeicherten Dateien";
		if (await confirmClear({ label })) await cache.clear(server?.origin);
	}
</script>

<section
	class="section"
	aria-labelledby="settings-heading">
	<h2 id="settings-heading">Schneller laden</h2>
	<div class="surface">
		<div class="sheet">
			<label class="setting">
				<span class="text">
					<span class="title">Dateien auf diesem PC speichern</span>
					<span class="description">
						Karten, Tokens, Musik und Module kommen beim nächsten Mal von deiner Festplatte statt
						vom Server. Module werden beim Anmelden auf Änderungen geprüft.
					</span>
				</span>
				<Switch
					checked={settings.enabled}
					onCheckedChange={(enabled) => change({ enabled })}>
					<SwitchThumb />
				</Switch>
			</label>
			<label
				class="setting"
				data-disabled={settings.enabled ? undefined : ""}>
				<span class="text">
					<span class="title">Ganze Welt im Hintergrund laden</span>
					<span class="description">
						Holt auch Dateien, die du noch nicht gesehen hast. Beim ersten Mal kann das je nach Welt
						mehrere GB sein.
					</span>
				</span>
				<Switch
					checked={settings.world}
					disabled={!settings.enabled}
					onCheckedChange={(world) => change({ world })}>
					<SwitchThumb />
				</Switch>
			</label>
			<label
				class="setting"
				data-disabled={settings.enabled ? undefined : ""}>
				<span class="text">
					<span class="title">Höchstens belegen</span>
					<span class="description">
						Wird es mehr, verschwinden zuerst die Dateien, die am längsten nicht gebraucht wurden.
					</span>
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
	</div>
	<p class="note">Änderungen gelten ab dem nächsten Beitreten.</p>
</section>

<section
	class="section"
	aria-labelledby="stored-heading">
	<div class="section-header">
		<h2 id="stored-heading">
			Gespeichert{#if cache.bytes}: {formatBytes(cache.bytes)}{/if}
		</h2>
		<div class="actions">
			<Button onclick={() => cache.openFolder()}>
				<FolderOpenIcon aria-hidden="true" />
				Ordner öffnen
			</Button>
			{#if cache.servers.length > 1}
				<Button onclick={() => clear()}>
					<Trash2Icon aria-hidden="true" />
					Alles löschen
				</Button>
			{/if}
		</div>
	</div>

	{#if cache.servers.length}
		<ul class="surface">
			{#each cache.servers as server (server.origin)}
				<li class="stored sheet">
					<div class="text">
						<p class="title">{nameOf(server)}</p>
						<p class="description">
							{formatBytes(server.bytes)} in {server.files.toLocaleString("de-DE")}
							{server.files === 1 ? "Datei" : "Dateien"}
						</p>
					</div>
					<Tip label={`Dateien von ${nameOf(server)} löschen`}>
						{#snippet children(props)}
							<Button
								{...props}
								data-variant="ghost"
								data-size="icon"
								onclick={() => clear(server)}>
								<Trash2Icon aria-hidden="true" />
							</Button>
						{/snippet}
					</Tip>
				</li>
			{/each}
		</ul>
	{:else}
		<EmptyState
			title="Noch nichts gespeichert"
			description="Tritt einem Server bei. Ab dem zweiten Mal lädt er von deiner Festplatte." />
	{/if}
</section>

<ConfirmDelete
	confirm={confirmClear}
	description="Beim nächsten Beitreten werden die Dateien wieder vom Server geladen." />

<style>
	.section {
		display: grid;
		gap: 0.75rem;
	}

	.section-header,
	.actions {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 0.5rem 1rem;
	}

	.actions {
		gap: 0.5rem;
	}

	.setting,
	.stored {
		display: grid;
		grid-template-columns: 1fr auto;
		align-items: center;
		gap: 1.5rem;
		padding: 0.875rem 1rem;
	}

	.setting + .setting,
	.stored + .stored {
		border-top: 1px solid var(--border);
	}

	.setting[data-disabled] .text {
		opacity: 0.6;
	}

	.text {
		display: grid;
		gap: 0.125rem;
		min-width: 0;
	}

	.title {
		font-weight: 600;
	}

	.description {
		max-width: 62ch;
		color: var(--muted-foreground);
		font-size: 0.875rem;
		text-wrap: pretty;
	}

	.note {
		color: var(--muted-foreground);
		font-size: 0.875rem;
	}

	select {
		height: 2rem;
		padding-inline: 0.625rem;
		border: 1px solid var(--input);
		border-radius: var(--radius);
		background: var(--control);

		&:focus-visible {
			outline: 2px solid var(--primary);
			outline-offset: 2px;
		}

		& option {
			background: var(--card);
			color: var(--foreground);
		}
	}
</style>
