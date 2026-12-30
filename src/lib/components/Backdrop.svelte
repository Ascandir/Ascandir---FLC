<script lang="ts">
	import { fade } from "svelte/transition";
	import { prefersReducedMotion } from "svelte/motion";

	import Rune from "#lib/components/Rune.svelte";
	import { cache } from "#lib/scripts/cache.svelte.js";
	import { worldOf } from "#lib/scripts/status.svelte.js";

	interface Props {
		/** The server whose world is shown. */
		url?: string;
		/** Nothing at all, for views full of text. */
		plain?: boolean;
	}

	let { url, plain = false }: Props = $props();

	const origin = $derived(url ? cache.forUrl(url)?.origin : undefined);
	const world = $derived(url ? worldOf(url) : undefined);
	let cover = $state<string>();

	$effect(() => {
		const known = origin && world?.hasCover;
		let current = true;
		void (known ? cache.cover(origin, world.title ?? null, world.id) : Promise.resolve(undefined))
			.catch(() => undefined)
			.then((picture) => {
				if (current) cover = picture;
			});
		return () => (current = false);
	});
</script>

<div
	class="backdrop"
	aria-hidden="true">
	{#if cover}
		{#key cover}
			<img
				src={cover}
				alt=""
				onerror={() => (cover = undefined)}
				transition:fade={{ duration: prefersReducedMotion.current ? 0 : 350 }} />
		{/key}
	{:else if !plain}
		<div class="rune"><Rune /></div>
	{/if}
</div>

<style>
	.backdrop {
		position: fixed;
		inset: 0;
		z-index: -1;
		overflow: hidden;
		background: var(--canvas);
	}

	img {
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
		object-fit: cover;
	}

	.rune {
		position: absolute;
		right: -6rem;
		bottom: -9rem;
		width: 40rem;
		color: var(--surface);
	}
</style>
