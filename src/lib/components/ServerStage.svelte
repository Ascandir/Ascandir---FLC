<script lang="ts">
	import { onDestroy } from "svelte";
	import {
		CheckIcon,
		HatGlassesIcon,
		KeyRoundIcon,
		PencilIcon,
		RefreshCwIcon,
		Trash2Icon,
		TriangleAlertIcon
	} from "@lucide/svelte";
	import { createConfirm } from "@ui-sdk/svelte/alert-dialog";
	import { Button } from "@ui-sdk/svelte/button";
	import { DialogTrigger, type DialogController } from "@ui-sdk/svelte/dialog";

	import Alert from "#lib/components/ui/Alert.svelte";
	import ConfirmDelete from "#lib/components/ui/ConfirmDelete.svelte";
	import Tip from "#lib/components/ui/Tip.svelte";
	import { cache, formatBytes } from "#lib/scripts/cache.svelte.js";
	import type { Server } from "#lib/scripts/servers.svelte.js";
	import { statuses, systemName, worldOf } from "#lib/scripts/status.svelte.js";
	import { openServer } from "#lib/scripts/webview.svelte.js";

	interface Props {
		server: Server;
		editor: DialogController<Server | undefined>;
	}

	let { server, editor }: Props = $props();

	const status = $derived(statuses.of(server.url));
	const stored = $derived(cache.forUrl(server.url));
	const world = $derived(worldOf(server.url));
	const title = $derived(world?.title || server.label);

	const players = $derived.by(() => {
		const count = status.details?.users;
		if (!world) return "Online, gerade läuft keine Welt";
		if (count === undefined) return "Online";
		if (count === 0) return "Online, noch niemand da";
		return count === 1 ? "Online, 1 Spieler ist da" : `Online, ${count} Spieler sind da`;
	});

	const confirmClear = createConfirm<{ label: string }>();
	let error = $state("");
	let copied = $state(false);
	let copiedTimer: ReturnType<typeof setTimeout> | undefined;
	onDestroy(() => clearTimeout(copiedTimer));

	async function join(incognito: boolean) {
		error = "";
		try {
			await openServer(server, incognito);
		} catch (reason) {
			error = String(reason);
		}
	}

	async function clear() {
		if (!stored) return;
		const label = `Gespeicherte Dateien von ${server.label}`;
		if (await confirmClear({ label })) await cache.clear(stored.origin);
	}

	async function copyPassword() {
		await navigator.clipboard.writeText(server.password ?? "");
		copied = true;
		clearTimeout(copiedTimer);
		copiedTimer = setTimeout(() => (copied = false), 1500);
	}
</script>

<div class="stage">
	<div class="content">
		<div class="heading">
			<h1 data-long={title.length > 28 ? "" : undefined}>{title}</h1>
			<p
				class="status"
				data-reachability={status.reachability}
				role="status">
				<span
					class="mark"
					aria-hidden="true"></span>
				{#if status.reachability === "checking"}
					Verbindung wird geprüft
				{:else if status.reachability === "offline"}
					Nicht erreichbar
					<Button
						class="again"
						data-variant="ghost"
						data-size="sm"
						onclick={() => statuses.check(server.url)}>
						<RefreshCwIcon aria-hidden="true" />
						Erneut prüfen
					</Button>
				{:else if status.reachability === "login"}
					Anmeldung nötig, danach siehst du hier, wer da ist
				{:else if status.details?.partner}
					Bei {status.details.partner}
				{:else}
					{players}
				{/if}
			</p>
		</div>

		<div class="actions">
			<Button
				class="join"
				data-variant="solid"
				onclick={() => join(false)}>
				Beitreten
			</Button>
			<Tip
				label="Zusätzliches Fenster ohne Anmeldung"
				description="Damit kannst du auf demselben Server als zweiter Benutzer beitreten."
				side="top">
				{#snippet children(props)}
					<Button
						{...props}
						class="glass"
						onclick={() => join(true)}>
						<HatGlassesIcon aria-hidden="true" />
						Inkognito
					</Button>
				{/snippet}
			</Tip>
			{#if server.password}
				<Button
					class="glass"
					onclick={copyPassword}>
					{#if copied}
						<CheckIcon aria-hidden="true" />
						Kopiert
					{:else}
						<KeyRoundIcon aria-hidden="true" />
						Passwort kopieren
					{/if}
				</Button>
			{/if}
			<DialogTrigger
				controller={editor}
				payload={server}
				class="glass">
				<PencilIcon aria-hidden="true" />
				Bearbeiten
			</DialogTrigger>
		</div>

		{#if error}
			<Alert
				variant="destructive"
				icon={TriangleAlertIcon}
				title="Das Fenster konnte nicht geöffnet werden">
				{error}
			</Alert>
		{/if}

		{#if server.notes}
			<p class="notes">{server.notes}</p>
		{/if}

		<dl class="facts">
			{#if title !== server.label}
				<div>
					<dt>Server</dt>
					<dd>{server.label}</dd>
				</div>
			{/if}
			{#if world?.id && !world.title}
				<div>
					<dt>Welt</dt>
					<dd>{world.id}</dd>
				</div>
			{/if}
			{#if status.details?.system}
				<div>
					<dt>System</dt>
					<dd>{systemName(status.details.system)}</dd>
				</div>
			{/if}
			{#if status.details?.version}
				<div>
					<dt>Foundry</dt>
					<dd>{status.details.version}</dd>
				</div>
			{/if}
			<div>
				<dt>Auf diesem PC gespeichert</dt>
				<dd class="stored">
					{#if stored}
						{formatBytes(stored.bytes)}
						<Button
							data-variant="ghost"
							data-size="sm"
							onclick={clear}>
							<Trash2Icon aria-hidden="true" />
							Leeren
						</Button>
					{:else}
						noch nichts
					{/if}
				</dd>
			</div>
		</dl>
	</div>
</div>

<ConfirmDelete
	confirm={confirmClear}
	description="Beim nächsten Beitreten werden sie wieder vom Server geladen." />

<style>
	.stage {
		display: grid;
		align-content: end;
		min-height: 100svh;
		padding-top: 4rem;
	}

	.content {
		position: relative;
		display: grid;
		gap: 1.5rem;
		padding: 0 2.5rem 2.25rem;

		/* Darkens the picture behind the text, however long that gets, and nothing else. At the
		   title it still leaves 6:1 on a white picture. */
		&::before {
			content: "";
			position: absolute;
			inset: -11rem 0 0 -15.75rem;
			z-index: -1;
			background: linear-gradient(
				to top,
				rgb(17 19 21 / 0.95) 0%,
				rgb(17 19 21 / 0.76) calc(100% - 11rem),
				rgb(17 19 21 / 0) 100%
			);
		}
	}

	.heading {
		display: grid;
		gap: 0.625rem;
	}

	h1 {
		max-width: 18ch;
		font-family: var(--font-title);
		font-size: clamp(2.5rem, 6vw, 4rem);
		font-weight: 500;
		line-height: 1.04;
		letter-spacing: -0.01em;
		overflow-wrap: anywhere;
		text-wrap: balance;

		&[data-long] {
			max-width: 26ch;
			font-size: clamp(2rem, 4vw, 3rem);
		}
	}

	.status {
		display: flex;
		align-items: center;
		gap: 0.625rem;
		min-height: 1.75rem;
		font-size: 1rem;
	}

	.mark {
		width: 0.5rem;
		height: 0.5rem;
		border: 1.5px solid var(--ink-2);
		border-radius: 50%;

		[data-reachability="online"] & {
			border-color: var(--success);
			background: var(--success);
		}

		[data-reachability="offline"] & {
			border-color: var(--destructive);
		}
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: 0.625rem;

		& :global(:is([data-slot="button"], [data-slot="dialog-trigger"])) {
			height: 2.75rem;
			padding-inline: 1rem;
		}

		& :global(.join[data-slot="button"]) {
			min-width: 10rem;
			font-size: 1.0625rem;
			font-weight: 650;
		}
	}

	.notes {
		max-width: 60ch;
		max-height: 6rem;
		overflow-y: auto;
		white-space: pre-wrap;
	}

	.facts {
		display: flex;
		flex-wrap: wrap;
		gap: 0.75rem 2.25rem;
		padding-top: 1.125rem;
		border-top: 1px solid var(--line);

		& dt {
			color: var(--ink-2);
			font-size: 0.8125rem;
		}

		& dd {
			font-variant-numeric: tabular-nums;
		}

		& .stored {
			display: flex;
			align-items: center;
			gap: 0.375rem;
			height: 1.5rem;
		}
	}
</style>
