import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

type Edge = Parameters<ReturnType<typeof getCurrentWindow>["startResizeDragging"]>[0];

/** Clockwise from the top left, which is also how X11 numbers them. */
export const EDGES: Edge[] = [
	"NorthWest",
	"North",
	"NorthEast",
	"East",
	"SouthEast",
	"South",
	"SouthWest",
	"West"
];
const MOVE = 8;

// Tauri's own way does not work with Chromium on Linux, see x11_bridge.rs.
export const linux = navigator.userAgent.includes("Linux");

/** Rounds the window like the page draws its outline. The size on the screen may change later. */
export function roundWindow(radius: number) {
	void invoke("round_corners", { radius: Math.round(radius * devicePixelRatio) });
}

export function moveWindow(event: PointerEvent) {
	if (event.button !== 0) return;
	if (linux) void invoke("move_or_resize", { direction: MOVE });
	else void getCurrentWindow().startDragging();
}

export function resizeWindow(event: PointerEvent, edge: Edge) {
	if (event.button !== 0) return;
	if (linux) void invoke("move_or_resize", { direction: EDGES.indexOf(edge) });
	else void getCurrentWindow().startResizeDragging(edge);
}
