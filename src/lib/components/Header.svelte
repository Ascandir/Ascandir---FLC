<script lang="ts">
	import { getVersion } from "@tauri-apps/api/app";
	import { openUrl } from "@tauri-apps/plugin-opener";
	import { TabsIndicator, TabsList, TabsTab } from "@ui-sdk/svelte/tabs";

	import Badge from "#lib/components/ui/Badge.svelte";
	import ToolbarIncognito from "#lib/components/ToolbarIncognito.svelte";
	import ServerImportExport from "#lib/components/ServerImportExport.svelte";
	import ToolbarTheme from "#lib/components/ToolbarTheme.svelte";
	import ToolbarHotkeys from "#lib/components/ToolbarHotkeys.svelte";
	import ToolbarWebGL from "#lib/components/ToolbarWebGL.svelte";
</script>

<header class="header">
	<div class="inner">
		<button
			type="button"
			class="brand"
			aria-label="Projektseite auf GitHub öffnen"
			onclick={() => openUrl("https://github.com/Ascandir/Ascandir---FLC")}>
			<svg
				class="rune"
				viewBox="0 0 24 24"
				aria-hidden="true">
				<g
					fill="none"
					stroke="currentColor"
					stroke-miterlimit="10">
					<path
						d="M4.6 21.4 12 2.8l7.4 18.6"
						stroke-width="2.8" />
					<path
						d="M7.9 15.2 12 11.6l4.1 3.6"
						stroke-width="2.1" />
				</g>
				<path
					fill="currentColor"
					d="M12 16.4l1.9 2.5-1.9 2.5-1.9-2.5Z" />
			</svg>
			<span class="name">Ascandir</span>
			<svelte:boundary>
				<Badge mono>{await getVersion()}</Badge>
				{#snippet pending()}{/snippet}
				{#snippet failed()}{/snippet}
			</svelte:boundary>
		</button>

		<TabsList
			aria-label="Bereich"
			class="tabs">
			<TabsTab value="join">Beitreten</TabsTab>
			<TabsTab value="launch">Lokal starten</TabsTab>
			<TabsTab value="storage">Speicher</TabsTab>
			<TabsIndicator />
		</TabsList>

		<div class="actions">
			<ToolbarIncognito />
			<ServerImportExport />
			<ToolbarTheme />
			<ToolbarHotkeys />
			<ToolbarWebGL />
		</div>
	</div>
</header>

<style>
	.header {
		position: sticky;
		top: 0;
		z-index: 10;
		background: linear-gradient(180deg, #382316, var(--rail));

		/* The plank under the header. The grain stays on it, never behind text. */
		&::after {
			content: "";
			display: block;
			height: 7px;
			border-block: 1px solid var(--bronze-dark);
			background: var(--grain), linear-gradient(180deg, #7d5a32, #4e321e);
		}
	}

	.inner {
		display: grid;
		grid-template-columns: 1fr auto 1fr;
		align-items: center;
		gap: 1rem;
		max-width: 52rem;
		height: 3.5rem;
		margin-inline: auto;
		padding-inline: 1rem;
	}

	.brand {
		display: inline-flex;
		align-items: center;
		gap: 0.5rem;
		justify-self: start;
		border-radius: var(--radius);

		&:focus-visible {
			outline: 2px solid var(--primary);
			outline-offset: 2px;
		}
	}

	.rune {
		width: 1.625rem;
		height: 1.625rem;
		color: var(--bronze-light);
	}

	.name {
		font-family: var(--font-display);
		font-size: 1.1875rem;
		letter-spacing: 0.02em;
		line-height: 1;
	}

	.header :global(.tabs[data-slot="tabs-list"]) {
		position: relative;
		align-self: stretch;
		gap: 0.25rem;
		border-bottom: 0;
	}

	.header :global([data-slot="tabs-tab"]) {
		height: 100%;
		margin-bottom: 0;
		padding-inline: 1rem;
		border-bottom: 0;
	}

	.header :global([data-slot="tabs-tab"][data-selected]) {
		color: var(--foreground);
	}

	.header :global([data-slot="tabs-indicator"]) {
		position: absolute;
		bottom: -1px;
		left: var(--active-tab-left);
		width: var(--active-tab-width);
		height: 2px;
		border-radius: 2px 2px 0 0;
		background: var(--primary);
		transition:
			left 200ms var(--ease-out),
			width 200ms var(--ease-out);
	}

	.header :global([data-slot="tabs-indicator"]:not([data-visible])) {
		display: none;
	}

	.header :global([data-slot="tabs-indicator"][data-activation-direction="none"]) {
		transition: none;
	}

	.actions {
		display: flex;
		align-items: center;
		justify-self: end;
		gap: 0.25rem;
	}
</style>
