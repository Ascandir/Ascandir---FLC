<script lang="ts">
	import { TriangleAlertIcon } from "@lucide/svelte";
	import { openUrl } from "@tauri-apps/plugin-opener";
	import { Button } from "@ui-sdk/svelte/button";

	import Alert from "#lib/components/ui/Alert.svelte";
	import { formatBytes } from "#lib/scripts/cache.svelte.js";
	import { update } from "#lib/scripts/update.svelte.js";

	const size = $derived(update.latest?.size);
</script>

{#if update.latest}
	{const { version, url } = $derived(update.latest)}
	<section aria-labelledby="update-heading">
		<div class="title">
			<h2 id="update-heading">Version {version} ist da</h2>
			{#if !size}
				<Button
					data-variant="solid"
					onclick={() => openUrl(url)}>
					Herunterladen
				</Button>
			{:else if !update.progress}
				<Button
					data-variant="solid"
					onclick={() => update.install()}>
					Jetzt aktualisieren
				</Button>
			{/if}
		</div>
		{#if update.notes.length}
			<ul>
				{#each update.notes as note (note)}
					<li>{note}</li>
				{/each}
			</ul>
		{/if}
		{#if update.progress && size}
			<div class="progress">
				{#if update.progress.step === "loading"}
					<progress
						aria-labelledby="update-step"
						max={size}
						value={update.progress.bytes}></progress>
				{:else}
					<progress aria-labelledby="update-step"></progress>
				{/if}
				<p>
					<span
						id="update-step"
						role="status">
						{update.progress.step === "loading" ? "Wird geladen" : "Wird installiert"}
					</span>
					{#if update.progress.step === "loading"}
						<span>{formatBytes(update.progress.bytes)} von {formatBytes(size)}</span>
					{/if}
				</p>
			</div>
		{:else if size}
			<p class="hint">
				{formatBytes(size)}. Danach startet die App neu, offene Foundry-Fenster schließen sich.
				Server, Einstellungen und gespeicherte Dateien bleiben.
			</p>
		{:else}
			<p class="hint">Diese Installation kann sich nicht selbst aktualisieren.</p>
		{/if}
		{#if update.error}
			<Alert
				variant="destructive"
				icon={TriangleAlertIcon}>
				{update.error}
			</Alert>
		{/if}
	</section>
{/if}

<style>
	section {
		display: grid;
		gap: 0.75rem;
		padding: 1rem;
		border: 1px solid var(--accent);
		border-radius: var(--radius-panel);
	}

	.title {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 1rem;
	}

	h2 {
		font-size: 1.125rem;
		font-weight: 600;
	}

	ul {
		display: grid;
		gap: 0.375rem;
		padding-inline-start: 1.125rem;
		list-style: disc;

		& ::marker {
			color: var(--ink-2);
		}
	}

	li {
		max-width: 62ch;
		text-wrap: pretty;
	}

	.hint,
	.progress p {
		color: var(--ink-2);
		font-size: 0.875rem;
		text-wrap: pretty;
	}

	.progress {
		display: grid;
		gap: 0.5rem;

		& p {
			display: flex;
			justify-content: space-between;
			font-variant-numeric: tabular-nums;
		}
	}

	progress {
		width: 100%;
		height: 0.375rem;
		border: 0;
		border-radius: 999px;
		overflow: hidden;
		appearance: none;
		background: var(--raised);

		&::-webkit-progress-bar {
			background: transparent;
		}

		&::-webkit-progress-value {
			border-radius: 999px;
			background: var(--accent);
		}

		&:indeterminate {
			background: linear-gradient(var(--accent), var(--accent)) no-repeat -50% 0 / 33% 100%
				var(--raised);
			animation: along 1.4s ease-in-out infinite alternate;
		}
	}

	@keyframes along {
		from {
			background-position-x: 0;
		}
		to {
			background-position-x: 100%;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		progress:indeterminate {
			background-size: 100% 100%;
			animation: none;
		}
	}
</style>
