<script lang="ts">
	import { SaveIcon, FileDownIcon, FileUpIcon, TriangleAlertIcon } from "@lucide/svelte";
	import { Button } from "@ui-sdk/svelte/button";
	import {
		Dialog,
		DialogBackdrop,
		DialogClose,
		DialogContent,
		DialogDescription,
		DialogTitle,
		DialogTrigger
	} from "@ui-sdk/svelte/dialog";

	import Alert from "#lib/components/ui/Alert.svelte";
	import Tip from "#lib/components/ui/Tip.svelte";
	import {
		applyServerList,
		exportServerList,
		importServerList,
		type ImportMode,
		type ServerList
	} from "#lib/scripts/server-list.svelte.js";

	let open = $state(false);
	let error = $state("");
	let pending = $state<ServerList | null>(null);

	function reset() {
		error = "";
		pending = null;
	}

	async function handleExport() {
		error = "";
		const result = await exportServerList();

		if (result.success) {
			open = false;
			return;
		}

		if (!("cancelled" in result)) error = result.error;
	}

	async function handleImportPick() {
		error = "";
		const result = await importServerList();

		if (result.success) {
			pending = result.data;
			return;
		}

		if (!("cancelled" in result)) error = result.error;
	}

	function handleImport(mode: ImportMode) {
		if (!pending) return;
		applyServerList(pending, mode);
		open = false;
	}
</script>

<Dialog
	bind:open
	onOpenChangeComplete={(isOpen) => !isOpen && reset()}>
	<Tip label="Serverliste importieren oder exportieren">
		{#snippet children(props)}
			<DialogTrigger
				{...props}
				data-variant="ghost"
				data-size="icon">
				<SaveIcon aria-hidden="true" />
			</DialogTrigger>
		{/snippet}
	</Tip>
	<DialogBackdrop />
	<DialogContent>
		{#if pending}
			<div class="heading">
				<DialogTitle>Server importieren</DialogTitle>
				<DialogDescription>
					Die Datei enthält {pending.servers.length} Server und {pending.nodeservers.length} lokale Server.
				</DialogDescription>
			</div>

			<div class="choices">
				<Button
					class="choice"
					onclick={() => handleImport("append")}>
					<span class="choice-title">Anhängen</span>
					<span class="choice-description">Deine Server bleiben, diese kommen dazu</span>
				</Button>
				<Button
					class="choice"
					data-variant="destructive"
					onclick={() => handleImport("replace")}>
					<span class="choice-title">Ersetzen</span>
					<span class="choice-description">Deine bisherigen Server werden überschrieben</span>
				</Button>
			</div>
		{:else}
			<div class="heading">
				<DialogTitle>Serverliste importieren oder exportieren</DialogTitle>
				<DialogDescription
					>Sichere deine Serverliste oder lade eine vorhandene, auch aus dem originalen FLC.</DialogDescription>
			</div>

			<div class="choices">
				<Button
					class="choice"
					onclick={handleImportPick}>
					<span class="choice-title"><FileDownIcon aria-hidden="true" /> Aus JSON importieren</span>
					<span class="choice-description">Server aus einer Datei übernehmen</span>
				</Button>
				<Button
					class="choice"
					onclick={handleExport}>
					<span class="choice-title"><FileUpIcon aria-hidden="true" /> Als JSON exportieren</span>
					<span class="choice-description">Deine Server in eine Datei schreiben</span>
				</Button>
			</div>
		{/if}

		{#if error}
			<Alert
				variant="destructive"
				icon={TriangleAlertIcon}
				title="Das hat nicht geklappt">
				{error}
			</Alert>
		{/if}

		<div class="dialog-actions">
			<DialogClose>{pending ? "Abbrechen" : "Schließen"}</DialogClose>
		</div>
	</DialogContent>
</Dialog>

<style>
	.heading {
		display: grid;
		gap: 0.375rem;
	}

	.choices {
		display: grid;
		gap: 0.5rem;
	}

	.choices :global(.choice[data-slot="button"]) {
		flex-direction: column;
		align-items: flex-start;
		gap: 0.125rem;
		height: auto;
		padding: 0.75rem 1rem;
		text-align: start;
		white-space: normal;
	}

	.choice-title {
		display: inline-flex;
		align-items: center;
		gap: 0.5rem;

		& :global(svg) {
			width: 1rem;
			height: 1rem;
		}
	}

	.choice-description {
		color: var(--muted-foreground);
		font-weight: 400;
	}

	.choices :global([data-variant="destructive"] .choice-description) {
		color: inherit;
		opacity: 0.85;
	}

	.choices :global([data-pending]) {
		cursor: progress;
	}
</style>
