export type Graphics = "hardware" | "software" | "missing";

// Renderers that draw on the CPU: Chromium's SwiftShader, Mesa's llvmpipe/softpipe/lavapipe,
// and Windows' fallback driver.
const SOFTWARE_RENDERER = /swiftshader|llvmpipe|softpipe|lavapipe|software|basic render driver/i;

function createContext(failIfMajorPerformanceCaveat: boolean) {
	return document.createElement("canvas").getContext("webgl2", {
		powerPreference: "high-performance",
		failIfMajorPerformanceCaveat
	});
}

/** Whether Foundry will be drawn by the graphics card. */
export function detectGraphics(): { status: Graphics; renderer: string } {
	// The browser refuses a context with this flag when it would render in software.
	const accelerated = createContext(true);
	const gl = accelerated ?? createContext(false);
	if (!gl) return { status: "missing", renderer: "" };

	const info = gl.getExtension("WEBGL_debug_renderer_info");
	const name: unknown = gl.getParameter(info ? info.UNMASKED_RENDERER_WEBGL : gl.RENDERER);
	const renderer = typeof name === "string" ? name : "";
	gl.getExtension("WEBGL_lose_context")?.loseContext();

	const software = !accelerated || SOFTWARE_RENDERER.test(renderer);
	return { status: software ? "software" : "hardware", renderer };
}
