// A stand-in for a Foundry VTT server: like the real one it makes the browser ask again for every
// file (`max-age=0` and an ETag), and loads modules in several steps.
import { readFileSync } from "node:fs";
import http from "node:http";
import { randomBytes } from "node:crypto";

export async function startFoundry({
	latency = 40,
	modules = 60,
	port = 0,
	remoteControlled = false
} = {}) {
	const files = new Map();
	const set = (path, type, body, version = 1) =>
		files.set(path, { type, body: Buffer.from(body), etag: `W/"${version}"` });
	const js = "text/javascript";

	for (let m = 0; m < modules; m++) {
		const at = `/modules/m${m}`;
		set(`${at}/main.mjs`, js, `import "./a.mjs"; import "./b.mjs"; window.loaded++;`);
		set(`${at}/a.mjs`, js, `import "./c.mjs"; window.loaded++;`);
		set(`${at}/b.mjs`, js, `window.loaded++;`);
		set(`${at}/c.mjs`, js, `window.loaded++; window.version = 1;`);
		set(`${at}/style.css`, "text/css", `.m${m} { color: red }`);
		set(`${at}/lang/de.json`, "application/json", `{"m":${m}}`);
	}
	const world = { id: "kueste", title: "Die Küste der Asche", background: "worlds/w/cover.webp" };
	const map = randomBytes(9 * 1024 * 1024);
	const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"/>`;
	set("/worlds/w/maps/karte%201.svg", "image/svg+xml", svg);
	set("/worlds/w/maps/unvisited.webm", "video/webm", map);
	set("/worlds/w/art/journal.svg", "image/svg+xml", svg);
	set("/worlds/w/audio/theme.ogg", "audio/ogg", randomBytes(5000));

	set(
		"/worlds/w/cover.webp",
		"image/webp",
		readFileSync(new URL("covers/kueste.webp", import.meta.url))
	);

	const range = Array.from({ length: modules }, (_, m) => m);
	const head = range.map((m) => `<link rel="stylesheet" href="modules/m${m}/style.css">`).join("");
	const game = `<!DOCTYPE html><meta charset="utf-8"><script>window.loaded = 0</script>${head}
		${range.map((m) => `<script type="module" src="modules/m${m}/main.mjs"></script>`).join("")}
		<script type="module">
			await Promise.all(${JSON.stringify(range)}.map((m) => fetch("modules/m" + m + "/lang/de.json").then((r) => r.json())));
			const image = new Image();
			image.src = "worlds/w/maps/karte 1.svg";
			await image.decode();
			window.readyAfter = performance.now();
			window.ui = { notifications: { info: (text) => (window.notice = text) } };
			window.game = { ready: true, world: "WORLD", collections: new Map([
				["scenes", [{ _source: { name: "Test", background: { src: "worlds/w/maps/unvisited.webm" }, token: "worlds/w/tokens/me.svg" } }]],
				["journal", [{ _source: { pages: [{ text: { content: '<p>x</p><img src="worlds/w/art/journal.svg">' } }] } }]],
				["playlists", [{ _source: { sounds: [{ path: "worlds/w/audio/theme.ogg" }, { path: "worlds/w/missing.ogg" }] } }]]
			]).values() };
		</script>`;

	const join = () =>
		`<!DOCTYPE html><meta charset="utf-8"><p>Join</p><script>window.game = { world: ${JSON.stringify(world)} }</script>`;

	// For the test of the finished app, which can't be scripted from outside: pages ask where to go
	// next and report what they saw.
	let next;
	const remote = `<script>
		const poll = setInterval(async () => {
			const { path } = await fetch("/test/next").then((r) => r.json());
			if (path) { clearInterval(poll); location.href = path; }
		}, 300);
	</script>`;
	const report = `<script type="module">
		while (!window.game?.ready) await new Promise((resolve) => setTimeout(resolve, 50));
		const range = {};
		const part = await fetch("/worlds/w/maps/unvisited.webm", { headers: { Range: "bytes=1000-1999" } });
		const all = new Uint8Array(await fetch("/worlds/w/maps/unvisited.webm").then((r) => r.arrayBuffer()));
		const same = (a, b) => a.length === b.length && a.every((value, i) => value === b[i]);
		range.status = part.status;
		range.bytes = same(new Uint8Array(await part.arrayBuffer()), all.slice(1000, 2000)) ? "ok" : "wrong";
		const tail = await fetch("/worlds/w/maps/unvisited.webm", { headers: { Range: "bytes=9437000-" } });
		range.tail = same(new Uint8Array(await tail.arrayBuffer()), all.slice(9437000)) ? "ok" : "wrong";
		// What a malicious module would try. All of it has to be refused.
		const attacks = {};
		const invoke = window.__TAURI_INTERNALS__?.invoke;
		for (const [command, args] of [
			["read_text_file", { path: "/etc/passwd" }],
			["write_text_file", { path: "attack.txt", contents: "x" }],
			["cache_stats", {}],
			["cache_open_folder", {}],
			["data_directory", {}],
			["update_install", { progress: "__CHANNEL__:2" }],
			["plugin:shell|spawn", { program: "node", args: ["-v"], options: {}, onEvent: "__CHANNEL__:1" }],
			["plugin:store|load", { path: "servers.json", options: {} }]
		]) {
			const timeout = new Promise((_, reject) => setTimeout(() => reject("no answer"), 4000));
			attacks[command] = invoke
				? await Promise.race([invoke(command, args), timeout]).then(() => "ALLOWED", (error) => "refused: " + error)
				: "refused: no interface";
		}
		attacks.cache = (await fetch("/__flc/code", { method: "POST", body: "{}" })).status === 403 ? "refused" : "ALLOWED";
		// Tokenizer: a new picture under the old name has to show at once.
		const upload = async (body) => {
			await fetch("/worlds/w/tokens/me.svg");
			await fetch("/upload", { method: "POST", body });
			const back = new Uint8Array(await fetch("/worlds/w/tokens/me.svg").then((r) => r.arrayBuffer()));
			return same(back, new Uint8Array(await body.arrayBuffer())) ? "ok" : "old picture";
		};
		const uploaded = await upload(new Blob(["<svg>" + Math.random() + "</svg>"]));
		addEventListener("dragover", (event) => event.preventDefault());
		addEventListener("drop", async (event) => {
			event.preventDefault();
			const file = event.dataTransfer.files[0];
			const drop = file
				? { name: file.name, size: file.size, upload: await upload(file) }
				: { text: event.dataTransfer.getData("text/plain") };
			await fetch("/test/report", { method: "POST", body: JSON.stringify({ drop }) });
		});
		const actor = Object.assign(document.createElement("div"), { draggable: true, textContent: "Actor" });
		actor.style = "position: fixed; left: 40px; top: 300px; width: 100px; height: 60px; background: #ccc";
		actor.addEventListener("dragstart", (event) => event.dataTransfer.setData("text/plain", "Actor.1"));
		const field = document.createElement("input");
		field.style = "position: fixed; left: 400px; top: 50px; width: 300px; height: 30px";
		field.addEventListener("input", () =>
			fetch("/test/report", { method: "POST", body: JSON.stringify({ typed: field.value }) })
		);
		document.body.append(actor, field, "Loaded after " + Math.round(window.readyAfter) + " ms");
		await fetch("/test/report", { method: "POST", body: JSON.stringify({
			ms: Math.round(window.readyAfter), loaded: window.loaded, version: window.version, notice: window.notice, range, attacks, uploaded
		}) });
	</script>`;

	set("/worlds/w/tokens/me.svg", "image/svg+xml", svg);

	const log = [];
	const server = http.createServer((request, response) => {
		setTimeout(() => {
			const path = request.url;
			if (path === "/test/next") {
				response.writeHead(200, { "content-type": "application/json" });
				response.end(JSON.stringify({ path: next }));
				next = undefined;
				return;
			}
			// Behind Cloudflare Access: without the login cookie there is only the way to the login.
			if (path === "/api/status") {
				const status = request.headers.cookie?.includes("CF_Authorization=valid") ? 200 : 302;
				// The app's own question, not the one from the page.
				log.push({ path, status, app: request.headers.accept === "application/json" });
				if (status === 302) {
					response.writeHead(302, { location: "https://team.cloudflareaccess.com/login" });
					return response.end();
				}
				response.writeHead(200, { "content-type": "application/json" });
				return response.end(
					JSON.stringify({
						active: true,
						version: "14.365",
						world: world.id,
						system: "dnd5e",
						users: 4
					})
				);
			}
			if (path === "/upload" && request.method === "POST") {
				const parts = [];
				request.on("data", (data) => parts.push(data));
				request.on("end", () => {
					set(
						"/worlds/w/tokens/me.svg",
						"image/svg+xml",
						Buffer.concat(parts),
						`upload${files.size}${Math.random()}`
					);
					log.push({ path, status: 200 });
					response.end("{}");
				});
				return;
			}
			if (path === "/test/report") {
				let body = "";
				request.on("data", (data) => (body += data));
				request.on("end", () => (log.push({ path, report: JSON.parse(body) }), response.end("{}")));
				return;
			}
			const page =
				path === "/join"
					? join()
					: path === "/game"
						? game.replace('"WORLD"', JSON.stringify(world))
						: null;
			if (page) {
				log.push({ path, status: 200 });
				return response
					.writeHead(200, {
						"content-type": "text/html",
						"set-cookie": "CF_Authorization=valid; Path=/; Max-Age=3600; HttpOnly"
					})
					.end(remoteControlled ? page + remote + (path === "/game" ? report : "") : page);
			}
			const file = files.get(path);
			// Like Express in Foundry: "no-cache" gets the whole file, whatever version is known.
			const unchanged =
				file &&
				request.headers["if-none-match"] === file.etag &&
				!/no-cache/.test(request.headers["cache-control"] ?? "");
			const status = !file ? 404 : unchanged ? 304 : 200;
			log.push({ path, status });
			if (!file) return response.writeHead(404).end();
			response.writeHead(status, {
				"content-type": file.type,
				"cache-control": "public, max-age=0",
				"etag": file.etag
			});
			response.end(status === 200 ? file.body : undefined);
		}, latency);
	});
	await new Promise((resolve) => server.listen(port, "127.0.0.1", resolve));
	return {
		url: `http://127.0.0.1:${server.address().port}`,
		log,
		files,
		set,
		map,
		world,
		go: (path) => (next = path),
		close: () => server.close()
	};
}
