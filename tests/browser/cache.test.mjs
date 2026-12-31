// Runs the script from `src-tauri/src/cache/page.js` and the real cache in a real Chromium. Only the
// thin CEF layer is replaced by Playwright's request interception.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdtempSync, readFileSync, readdirSync as readdirs, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium } from "playwright";
import { startFoundry } from "./foundry.mjs";

const root = new URL("../../src-tauri/", import.meta.url).pathname;
const directory = mkdtempSync(join(tmpdir(), "flc-"));
const foundry = await startFoundry();
const bridge = spawn(join(root, "cache-core/target/debug/examples/bridge"), [directory]);
const bridgePort = await new Promise((resolve) =>
	bridge.stdout.once("data", (data) => resolve(String(data).trim()))
);
const script = readFileSync(join(root, "src/cache/page.js"), "utf8").replace(
	"= __FLC__;",
	`= ${JSON.stringify({ token: "test-token", hosts: [new URL(foundry.url).host], world: true })};`
);

const browser = await chromium.launch();
const until = async (what, test) => {
	for (let i = 0; i < 300; i++) {
		if (await test()) return;
		await new Promise((resolve) => setTimeout(resolve, 100));
	}
	throw new Error(`Timed out: ${what}`);
};

async function open(withCache = true) {
	const context = await browser.newContext();
	const page = await context.newPage();
	page.on("pageerror", (error) => console.error("page error:", error.message));
	page.on("console", (m) => m.type() === "warning" && console.error("page:", m.text()));
	if (withCache) {
		await page.addInitScript(script);
		await page.route("**/*", async (route) => {
			const request = route.request();
			const headers = { "x-method": request.method(), "x-url": request.url() };
			headers["x-page"] = request.isNavigationRequest() ? "1" : "0";
			for (const [name, value] of Object.entries(request.headers())) headers[`h-${name}`] = value;
			const answer = await fetch(`http://127.0.0.1:${bridgePort}`, {
				method: "POST",
				headers,
				body: request.postDataBuffer() ?? undefined
			});
			if (answer.status === 599) return route.fallback();
			await route.fulfill({
				status: answer.status,
				headers: Object.fromEntries(answer.headers),
				body: Buffer.from(await answer.arrayBuffer())
			});
		});
	}
	return page;
}
const visit = async (page, path) => {
	foundry.log.length = 0;
	await page.goto(foundry.url + path);
	if (path === "/game") await page.waitForFunction(() => window.game?.ready);
	return {
		ms: Math.round(await page.evaluate(() => window.readyAfter ?? 0)),
		requests: foundry.log.length
	};
};
const index = () => {
	const [dir] = readdirs(directory);
	return JSON.parse(readFileSync(join(directory, dir, "index.json"), "utf8"));
};
const stats = () => index().entries;
try {
	const plain = await open(false);
	await visit(plain, "/game");
	const before = await visit(plain, "/game");
	await plain.close();

	let page = await open();
	await visit(page, "/game");
	const expected = 60 * 6 + 6;
	await until("everything stored", () => {
		try {
			return Object.keys(stats()).length === expected;
		} catch {
			return false;
		}
	});
	const map = stats()["/worlds/w/maps/unvisited.webm"];
	assert.equal(map.size, foundry.map.length, "large files arrive in one piece");
	const [dir] = readdirs(directory);
	assert.ok(readFileSync(join(directory, dir, "files", map.file)).equals(foundry.map));
	await page.close();

	// The usual evening: login page, then the game.
	page = await open();
	await visit(page, "/join");
	const code = 60 * 6;
	await until("code checked", () => foundry.log.filter((r) => r.status === 304).length === code);
	await page.waitForTimeout(500);
	const after = await visit(page, "/game");
	assert.equal(after.requests, 1, "only the page itself comes from the server");
	assert.equal(await page.evaluate(() => window.loaded), 240);
	assert.equal(await page.evaluate(() => window.notice), undefined);

	// A module update is used right away.
	foundry.set("/modules/m59/c.mjs", "text/javascript", "window.loaded++; window.version = 2;", 2);
	await visit(page, "/join");
	await until("code checked again", () =>
		foundry.log.some((r) => r.path.endsWith("m59/c.mjs") && r.status === 200)
	);
	await page.waitForTimeout(500);
	await visit(page, "/game");
	assert.equal(await page.evaluate(() => window.version), 2);

	// Entering the game before the check is done must not use old code either.
	foundry.set("/modules/m59/c.mjs", "text/javascript", "window.loaded++; window.version = 3;", 3);
	await visit(page, "/join");
	await visit(page, "/game");
	assert.equal(await page.evaluate(() => window.version), 3);

	// Another world on the same server: seeing its login page is enough.
	const kueste = { title: "Die Küste der Asche", cover: "/worlds/w/cover.webp" };
	await until("world described", () => index().worlds.kueste);
	assert.deepEqual(index().worlds, { kueste });
	foundry.set("/worlds/o/bild.svg", "image/svg+xml", "<svg/>");
	Object.assign(foundry.world, {
		id: "oneshots",
		title: "OneShots",
		background: "worlds/o/bild.svg"
	});
	await visit(page, "/join");
	await until("other world described", () => index().worlds.oneshots);
	const oneshots = { title: "OneShots", cover: "/worlds/o/bild.svg" };
	assert.deepEqual(index().worlds, { kueste, oneshots });
	assert.equal(index().title, "OneShots");
	assert.ok(stats()["/worlds/o/bild.svg"], "its picture is stored");

	// Pictures are compared in the background. Only one that really looks different is announced.
	const picture = "/worlds/w/test.webp";
	const look = async (body, version) => {
		foundry.set(picture, "image/webp", body, version);
		// An upload has all pictures compared again.
		await page.evaluate(() => fetch("/upload", { method: "POST" }));
		await visit(page, "/game");
		const etag = await page.evaluate(async (picture) => {
			const response = await fetch(picture);
			return response.headers.get("etag");
		}, picture);
		await until("picture compared", () => {
			const entry = stats()[picture];
			return entry?.etag === etag && entry.verified_at >= index().uploaded_at;
		});
		await page.waitForTimeout(1000);
		return {
			notice: await page.evaluate(() => window.notice),
			whole: foundry.log.filter((r) => r.path === picture && r.status === 200).length
		};
	};
	assert.equal((await look("one", 1)).notice, undefined, "new pictures are no news");
	// Once for the page, but not a second time for the comparison.
	assert.deepEqual(await look("one", 1), { notice: undefined, whole: 1 });
	assert.equal((await look("one", 2)).notice, undefined, "same picture with another date");
	assert.match((await look("two", 3)).notice, /geändert/);
	assert.equal((await look("two", 3)).notice, undefined, "quiet after reloading");

	console.log(`Reload without cache: ${before.ms} ms, ${before.requests} requests`);
	console.log(`With cache:           ${after.ms} ms, ${after.requests} request`);
	console.log("ok");
} finally {
	await browser.close();
	bridge.kill();
	foundry.close();
	rmSync(directory, { recursive: true, force: true });
}
