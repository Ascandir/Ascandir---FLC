// Renders the built FLC window with sample data: `node ui.shots.mjs <output directory>`.
import http from "node:http";
import { existsSync, readFileSync } from "node:fs";
import { extname, join } from "node:path";
import { chromium } from "playwright";

const out = process.argv[2] ?? ".";
const build = new URL("../../build/", import.meta.url).pathname;
const types = {
	".html": "text/html",
	".js": "text/javascript",
	".css": "text/css",
	".woff2": "font/woff2",
	".png": "image/png"
};
const server = http.createServer((request, response) => {
	const file = join(build, request.url === "/" ? "index.html" : request.url.split("?")[0]);
	if (!existsSync(file)) return response.writeHead(404).end();
	response.writeHead(200, { "content-type": types[extname(file)] ?? "application/octet-stream" });
	response.end(readFileSync(file));
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));

function mock(empty) {
	const data = empty
		? {}
		: {
				servers: [
					{
						id: "a",
						label: "Laurents Kampagne",
						url: "https://foundry.example.de",
						password: "x",
						order: 0
					},
					{ id: "b", label: "Pathfinder 1e", url: "https://pf1.example.de", order: 1 },
					{ id: "c", label: "Test-Container", url: "http://192.168.1.20:30001", order: 2 }
				],
				nodeservers: [
					{
						id: "n",
						label: "Eigene Welt",
						foundryPath: "/opt/foundry/main.js",
						port: 30000,
						order: 0
					}
				]
			};
	const stats = empty
		? []
		: [
				{ origin: "https://foundry.example.de", files: 4312, bytes: 6.4e9 },
				{ origin: "https://pf1.example.de", files: 1207, bytes: 8.1e8 }
			];
	let next = 1;
	window.isTauri = true;
	window.__TAURI_INTERNALS__ = {
		transformCallback: () => next++,
		unregisterCallback() {},
		metadata: {
			currentWindow: { label: "main" },
			currentWebview: { label: "main", windowLabel: "main" }
		},
		invoke: async (command, args) => {
			window.calls = [...(window.calls ?? []), [command, args]];
			switch (command) {
				case "plugin:app|version":
					return "0.1.0";
				case "data_directory":
					return "/data";
				case "plugin:path|join":
					return args.paths.join("/");
				case "plugin:store|load":
					return args.path.match(/(\w+)\.json/)[1];
				case "plugin:store|get":
					return [data[args.key], args.key in data];
				case "cache_stats":
					return stats;
				default:
					return null;
			}
		}
	};
	const original = window.fetch;
	window.fetch = async (url, options) => {
		const text = String(url);
		if (text.includes("api/status")) {
			if (text.includes("192.168")) throw new TypeError("offline");
			const pf = text.includes("pf1");
			return new Response(
				JSON.stringify({
					active: true,
					version: pf ? "13.351" : "14.365",
					system: pf ? "pf1" : "dnd5e",
					users: pf ? 0 : 4
				})
			);
		}
		if (text.includes("api.github.com"))
			return new Response(JSON.stringify({ tag_name: window.latest ?? "v0.1.0", html_url: "#" }));
		return original(url, options);
	};
}

const browser = await chromium.launch();
const shot = async (name, { empty = false, theme, act } = {}) => {
	const page = await browser.newPage({ viewport: { width: 900, height: 700 } });
	page.on("pageerror", (error) => console.error(name, error.message));
	page.on("console", (m) => m.type() === "error" && console.error(name, m.text()));
	await page.addInitScript(mock, empty);
	if (theme) await page.addInitScript((t) => localStorage.setItem("color-scheme", t), theme);
	await page.goto(`http://127.0.0.1:${server.address().port}/`);
	await page.waitForTimeout(600);
	await act?.(page);
	await page.waitForTimeout(400);
	await page.screenshot({ path: join(out, `${name}.png`) });
	await page.close();
};
const tab = (name) => (page) => page.getByRole("tab", { name }).click();
await shot("1-server");
await shot("2-speicher", { act: tab("Speicher") });
await shot("3-lokal", { act: tab("Lokal starten") });
await shot("4-formular", {
	act: (page) => page.getByRole("button", { name: "Server hinzufügen" }).click()
});
await shot("5-leer", { empty: true });
await shot("6-nacht", {
	act: (page) => page.getByRole("button", { name: "Zu Nacht wechseln" }).click()
});
await browser.close();
server.close();
