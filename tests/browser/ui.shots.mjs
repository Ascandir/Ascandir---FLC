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

function mock({ empty, selected, covers, world }) {
	const data = empty
		? {}
		: {
				selected,
				servers: [
					{
						id: "a",
						label: "Laurents Kampagne",
						url: "https://foundry.example.de",
						password: "x",
						order: 0
					},
					{
						id: "b",
						label: "Pathfinder",
						url: "https://pf1.example.de",
						order: 1,
						notes: "Donnerstags ab 20 Uhr"
					},
					{ id: "c", label: "Test-Container", url: "http://192.168.1.20:30001", order: 2 },
					{
						id: "d",
						label: "Eine Kampagne mit einem wirklich langen Namen",
						url: "https://d.example.de",
						order: 3
					}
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
				{
					origin: "https://foundry.example.de",
					title: "Die Küste der Asche",
					has_cover: true,
					worlds: {
						kueste: { title: "Die Küste der Asche", has_cover: true },
						wald: { title: "Kronen aus Moos", has_cover: true }
					},
					files: 4312,
					bytes: 6.7e9
				},
				{
					origin: "https://pf1.example.de",
					title: "Kronen aus Moos",
					has_cover: true,
					worlds: {},
					files: 1207,
					bytes: 8.1e8
				},
				{
					origin: "https://d.example.de",
					title: "Das außergewöhnlich lange Abenteuer von Donaudampf und Schifffahrt",
					has_cover: true,
					worlds: {},
					files: 1,
					bytes: 900
				}
			];
	const pictures = {
		"https://foundry.example.de": "kueste.webp",
		"https://pf1.example.de": "wald.webp",
		"https://d.example.de": "weiss.png"
	};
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
				case "plugin:window|is_maximized":
					return false;
				case "server_status": {
					if (args.url.includes("192.168")) throw new Error("offline");
					if (args.url.includes("d.example")) return { state: "login" };
					const pf = args.url.includes("pf1");
					const details = {
						active: true,
						version: pf ? "13.351" : "14.365",
						system: pf ? "pf1" : "dnd5e",
						users: pf ? 0 : 4,
						world: pf ? undefined : world
					};
					if (!pf && !world) return { state: "online", details: { active: false } };
					return { state: "online", details };
				}
				case "update_check":
					return window.latest ?? null;
				case "update_install":
					if (window.latest.fails) throw "Das Herunterladen ist gescheitert (Verbindung verloren).";
					window.calls.progress = args.progress;
					return new Promise(() => {});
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
				case "cache_cover":
					return Uint8Array.from(
						atob(covers[args.world === "wald" ? "wald.webp" : pictures[args.origin]]),
						(c) => c.charCodeAt(0)
					).buffer;
				default:
					return null;
			}
		}
	};
}

const browser = await chromium.launch();
const covers = Object.fromEntries(
	["kueste.webp", "wald.webp", "weiss.png"].map((name) => [
		name,
		readFileSync(new URL(`covers/${name}`, import.meta.url)).toString("base64")
	])
);
const shot = async (
	name,
	{ empty = false, selected = "a", world = "kueste", act, size = [1040, 680], latest } = {}
) => {
	const page = await browser.newPage({ viewport: { width: size[0], height: size[1] } });
	page.on("pageerror", (error) => console.error(name, error.message));
	page.on("console", (m) => m.type() === "error" && console.error(name, m.text()));
	await page.addInitScript(mock, { empty, selected, covers, world });
	if (latest) await page.addInitScript((release) => (window.latest = release), latest);
	await page.goto(`http://127.0.0.1:${server.address().port}/`);
	await page.waitForTimeout(700);
	await act?.(page);
	await page.waitForTimeout(500);
	await page.screenshot({ path: join(out, `${name}.png`) });
	await page.close();
};
const press = (name) => (page) =>
	page.getByRole("button", { name: new RegExp(`^${name}`) }).click();
await shot("1-server");
await shot("2-notiz", { selected: "b" });
await shot("3-offline", { selected: "c" });
await shot("4-lokal", { selected: "n" });
await shot("5-einstellungen", { act: press("Einstellungen") });
await shot("6-bearbeiten", { act: press("Bearbeiten") });
await shot("7-leer", { empty: true });
await shot("8-weiss-lang-klein", { selected: "d", size: [820, 560] });
await shot("9-gross", { size: [1920, 1080] });
const latest = {
	version: "9.0.0",
	notes:
		"- **Updates in der App:** Ein Klick lädt und installiert die neue Version.\n- Neue Fassung von Chromium mit Sicherheitsupdates.",
	url: "#",
	size: 144258767
};
const settings = { act: press("Einstellungen"), size: [1040, 1900] };
await shot("10-update", { ...settings, latest });
await shot("11-update-von-hand", {
	...settings,
	latest: { ...latest, size: null },
	size: [1040, 680]
});
const install = (step) => async (page) => {
	await press("Einstellungen")(page);
	await press("Jetzt aktualisieren")(page);
	if (step) await page.evaluate((message) => window.calls.progress.onmessage(message), step);
};
await shot("12-update-laedt", { latest, act: install({ step: "loading", bytes: 61e6 }) });
await shot("13-update-installiert", { latest, act: install({ step: "installing" }) });
await shot("14-update-fehler", { latest: { ...latest, fails: true }, act: install() });
await shot("15-andere-welt", { world: "wald" });
await shot("16-unbekannte-welt", { world: "oneshotsgalore" });
await shot("17-keine-welt", { world: "" });
await browser.close();
server.close();
