<script lang="ts">
	import { onMount } from "svelte";
	import { CopyIcon, MinusIcon, SquareIcon, XIcon } from "@lucide/svelte";
	import { getCurrentWindow } from "@tauri-apps/api/window";

	import { EDGES, linux, moveWindow, resizeWindow, roundWindow } from "#lib/scripts/frame.js";

	const RADIUS = 14;

	const frame = getCurrentWindow();
	let maximized = $state(false);

	onMount(() => {
		let ratio = 0;
		const refresh = async () => {
			if (ratio !== devicePixelRatio) {
				ratio = devicePixelRatio;
				roundWindow(RADIUS);
			}
			maximized = await frame.isMaximized();
		};
		void refresh();
		window.addEventListener("resize", refresh);
		return () => window.removeEventListener("resize", refresh);
	});
</script>

<div
	class="handle"
	aria-hidden="true"
	onpointerdown={moveWindow}
	ondblclick={() => frame.toggleMaximize()}>
</div>

{#if !maximized}
	{#if linux}
		<div
			class="outline"
			style:border-radius="{RADIUS}px"
			aria-hidden="true">
		</div>
	{/if}
	{#each EDGES as edge (edge)}
		<div
			class="edge"
			data-edge={edge}
			aria-hidden="true"
			onpointerdown={(event) => resizeWindow(event, edge)}>
		</div>
	{/each}
{/if}

<div
	class="controls"
	role="group"
	aria-label="Fenster">
	<button
		type="button"
		aria-label="Minimieren"
		onclick={() => frame.minimize()}>
		<MinusIcon aria-hidden="true" />
	</button>
	<button
		type="button"
		aria-label={maximized ? "Verkleinern" : "Maximieren"}
		onclick={() => frame.toggleMaximize()}>
		{#if maximized}
			<CopyIcon
				class="box restore"
				aria-hidden="true" />
		{:else}
			<SquareIcon
				class="box"
				aria-hidden="true" />
		{/if}
	</button>
	<button
		type="button"
		class="close"
		aria-label="Schließen"
		onclick={() => frame.close()}>
		<XIcon aria-hidden="true" />
	</button>
</div>

<style>
	.handle {
		position: fixed;
		inset: 0 0 auto;
		z-index: 1;
		height: 3.25rem;
	}

	.controls {
		position: fixed;
		top: 0.75rem;
		right: 0.75rem;
		z-index: 60;
		display: flex;
		overflow: hidden;
		border: 1px solid var(--line);
		border-radius: var(--radius);
		background: var(--glass);
		backdrop-filter: blur(24px);

		& button {
			display: grid;
			place-items: center;
			width: 2.5rem;
			height: 2rem;
			color: var(--ink-2);

			&:hover {
				background: rgb(255 255 255 / 0.1);
				color: var(--ink);
			}

			&:focus-visible {
				outline-offset: -2px;
			}
		}

		& .close:hover {
			background: #c4432f;
			color: #fff;
		}

		& :global(svg) {
			width: 1rem;
			height: 1rem;
			stroke-width: 1.75;
		}

		& :global(svg.box) {
			width: 0.8125rem;
			height: 0.8125rem;
		}

		& :global(svg.restore) {
			transform: scaleX(-1);
		}
	}

	/* Sets the window off from a dark desktop. Windows 11 draws a line like this itself. */
	.outline {
		position: fixed;
		inset: 0;
		z-index: 62;
		border: 1px solid rgb(255 255 255 / 0.14);
		pointer-events: none;
	}

	.edge {
		position: fixed;
		z-index: 61;

		&:is([data-edge="North"], [data-edge="South"]) {
			inset-inline: 1rem;
			height: 5px;
			cursor: ns-resize;
		}

		&:is([data-edge="East"], [data-edge="West"]) {
			inset-block: 1rem;
			width: 5px;
			cursor: ew-resize;
		}

		&:is([data-edge="NorthEast"], [data-edge="SouthWest"]) {
			width: 1rem;
			height: 1rem;
			cursor: nesw-resize;
		}

		&:is([data-edge="NorthWest"], [data-edge="SouthEast"]) {
			width: 1rem;
			height: 1rem;
			cursor: nwse-resize;
		}

		&[data-edge^="North"] {
			top: 0;
		}

		&[data-edge^="South"] {
			bottom: 0;
		}

		&[data-edge$="East"] {
			right: 0;
		}

		&[data-edge$="West"] {
			left: 0;
		}
	}
</style>
