<script lang="ts">
	import type { Snippet } from "svelte";
	import { GripVerticalIcon } from "@lucide/svelte";

	import { SortableHandle } from "#lib/components/ui/sortable-list.js";
	import { selection } from "#lib/scripts/selection.svelte.js";

	interface Props {
		id: string;
		label: string;
		ondblclick?: () => void;
		/** What is worth knowing without selecting it. */
		children?: Snippet;
	}

	let { id, label, ondblclick, children }: Props = $props();
</script>

<div class="item">
	<button
		type="button"
		class="entry"
		aria-current={selection.isCurrent(id) ? "true" : undefined}
		onclick={() => selection.show(id)}
		{ondblclick}>
		<span
			class="label"
			title={label}>{label}</span>
		<span class="aside">{@render children?.()}</span>
	</button>
	<SortableHandle
		value={id}
		class="grip"
		aria-label={`${label} verschieben`}>
		<GripVerticalIcon aria-hidden="true" />
	</SortableHandle>
</div>

<style>
	.item {
		position: relative;
	}

	.aside {
		display: inline-flex;
		flex-shrink: 0;
		align-items: center;
		gap: 0.25rem;
		color: var(--ink-2);
		font-size: 0.8125rem;
		font-variant-numeric: tabular-nums;

		& :global(svg) {
			width: 0.875rem;
			height: 0.875rem;
		}
	}

	.entry[aria-current] .aside {
		color: var(--ink);
	}

	.item :global(.grip[data-slot="sortable-handle"]) {
		position: absolute;
		inset-block: 0;
		left: 0;
		display: grid;
		place-items: center;
		width: 1rem;
		border-radius: var(--radius);
		color: var(--ink-2);
		cursor: grab;
		opacity: 0;
		touch-action: none;
	}

	.item :global(.grip svg) {
		width: 0.875rem;
		height: 0.875rem;
	}

	.item:hover :global(.grip),
	.item :global(.grip:focus-visible),
	.item :global(.grip[data-moving]) {
		opacity: 1;
	}
</style>
