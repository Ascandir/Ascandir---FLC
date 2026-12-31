// Runs in Foundry windows before the page's own scripts. Hands the files the page uses to FLC's
// cache and keeps them up to date. `__FLC__` is replaced with { token, hosts, world }.
(() => {
	const config = __FLC__;
	if (window.top !== window || !config.hosts.includes(location.host)) return;

	// Captured now, so modules that wrap `fetch` neither see nor slow down these requests.
	const fetch = window.fetch.bind(window);
	const PART = 4 * 1024 * 1024;
	const used = new Set();
	const own = new Set();
	const failed = new Set();
	// Set by uploads, which may replace any picture, such as the token of a character.
	let uploaded = false;

	const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
	const keyOf = (url) => {
		try {
			const parsed = new URL(url, location.href);
			return parsed.origin === location.origin ? parsed.pathname + parsed.search : null;
		} catch {
			return null;
		}
	};

	performance.setResourceTimingBufferSize?.(20000);
	new PerformanceObserver((list) => {
		for (const { name } of list.getEntries()) {
			const key = keyOf(name);
			if (!key || key.startsWith("/__flc/")) continue;
			if (/\/upload$/.test(key)) uploaded = true;
			else if (!own.has(key)) used.add(key);
		}
	}).observe({ type: "resource", buffered: true });

	async function command(name, body, headers = {}) {
		const response = await fetch(`/__flc/${name}`, {
			method: "POST",
			headers: { "x-flc-token": config.token, ...headers },
			// CEF can only hand over plain bytes, not streams or blobs.
			body: body instanceof Uint8Array ? body : JSON.stringify(body ?? {})
		});
		if (!response.ok) throw new Error(`FLC cache: ${name} ${response.status}`);
		return response.json();
	}

	// Returns "changed", "same" if exactly this content was stored before, or false if it can't be.
	async function store(key, response) {
		const type = response.headers.get("content-type") ?? "";
		const etag = response.headers.get("etag");
		const modified = response.headers.get("last-modified");
		const path = key.split("?")[0].toLowerCase();
		const usable =
			response.status === 200 &&
			!response.redirected &&
			// Without either there is no way to notice changes later.
			(etag || modified) &&
			!/no-store/i.test(response.headers.get("cache-control") ?? "") &&
			// A login page in place of the file.
			(!/text\/html/i.test(type) || /\.html?$/.test(path));
		if (!usable) {
			await response.body?.cancel();
			return false;
		}

		const id = Array.from(crypto.getRandomValues(new Uint8Array(12)), (byte) =>
			byte.toString(16).padStart(2, "0")
		).join("");
		let size = 0;
		let first = true;
		const send = async (parts, last) => {
			const bytes = new Uint8Array(parts.reduce((sum, part) => sum + part.length, 0));
			let offset = 0;
			for (const part of parts) {
				bytes.set(part, offset);
				offset += part.length;
			}
			size += bytes.length;
			const done = last ? { url: key, size, type, etag, modified } : undefined;
			const meta = encodeURIComponent(JSON.stringify({ id, first, done }));
			first = false;
			return command("put", bytes, { "x-flc-meta": meta });
		};

		const reader = response.body?.getReader();
		let parts = [];
		let pending = 0;
		while (reader) {
			const { done, value } = await reader.read();
			if (done) break;
			parts.push(value);
			pending += value.length;
			if (pending >= PART) {
				await send(parts, false);
				parts = [];
				pending = 0;
			}
		}
		const { changed } = await send(parts, true);
		return changed ? "changed" : "same";
	}

	// Runs `task` for all items, at most `limit` at a time.
	async function each(items, limit, task) {
		const queue = items.values();
		const run = async () => {
			for (const item of queue) await task(item);
		};
		await Promise.all(Array.from({ length: limit }, run));
	}

	async function download(keys, limit, cache) {
		await each(
			keys.filter((key) => !failed.has(key)),
			limit,
			async (key) => {
				own.add(key);
				try {
					const response = await fetch(key, {
						cache,
						priority: "low",
						redirect: "error",
						headers: { "x-flc-bypass": "1" }
					});
					if (!(await store(key, response))) failed.add(key);
				} catch {
					failed.add(key);
				}
			}
		);
	}

	// Compares stored files with the server. Unchanged ones cost a few bytes each.
	async function check(items, limit) {
		const changed = [];
		let fresh = [];
		let gone = [];
		const report = async () => {
			if (!fresh.length && !gone.length) return;
			const body = { fresh, gone };
			fresh = [];
			gone = [];
			await command("verified", body);
		};
		await each(items, limit, async ({ url, etag, modified }) => {
			own.add(url);
			// Without this the browser adds "no-cache", for which Foundry sends the whole file even if
			// it is the same.
			const headers = { "x-flc-bypass": "1", "Cache-Control": "max-age=0" };
			if (etag) headers["If-None-Match"] = etag;
			if (modified) headers["If-Modified-Since"] = modified;
			try {
				const response = await fetch(url, {
					cache: "no-store",
					priority: "low",
					redirect: "error",
					headers
				});
				if (response.status === 304) fresh.push(url);
				else if (response.status === 404 || response.status === 410) gone.push(url);
				else if (response.status === 200) {
					const stored = await store(url, response);
					if (stored === "changed") changed.push(url);
					else if (!stored) gone.push(url);
				}
				if (fresh.length + gone.length >= 100) await report();
			} catch {
				// Offline or logged out: stays unchecked.
			}
		});
		await report();
		return changed;
	}

	const FILE =
		/\.(webp|png|jpe?g|gif|svg|avif|bmp|tiff|apng|mp3|ogg|oga|opus|wav|flac|m4a|aac|mp4|webm|m4v|ogv|pdf|glb|gltf|woff2?|ttf|otf)(\?[^"'<>\s]*)?$/i;
	const EMBEDDED = /(?:src|href|poster)\s*=\s*["']([^"']+)["']|url\(\s*["']?([^"')]+)["']?\s*\)/gi;

	// Every file the documents of the world point to: maps, tokens, portraits, journals, music, ...
	async function worldFiles() {
		const found = new Set();
		const add = (text) => {
			if (!FILE.test(text) || text.includes("*") || /^(data|blob):/i.test(text)) return;
			const key = keyOf(text);
			if (key) found.add(key);
		};
		const walk = (value) => {
			const stack = [value];
			while (stack.length) {
				const item = stack.pop();
				if (typeof item === "string") {
					if (item.length < 1024 && !item.includes("<")) add(item);
					else for (const match of item.matchAll(EMBEDDED)) add(match[1] ?? match[2]);
				} else if (item && typeof item === "object") {
					for (const child of Object.values(item)) stack.push(child);
				}
			}
		};
		let last = performance.now();
		for (const collection of window.game.collections ?? []) {
			for (const document of collection) {
				try {
					walk(document._source ?? document.toObject?.());
				} catch {
					// A broken document must not stop the rest.
				}
				// Never block the game for more than a moment.
				if (performance.now() - last > 6) {
					await sleep(0);
					last = performance.now();
				}
			}
		}
		return [...found];
	}

	// Tells FLC's window what the world looks like. It asks the server's status which world runs, so
	// the name used there is what the world is filed under.
	async function describe() {
		const { title, background } = window.game?.world ?? window.game?.data?.world ?? {};
		if (!title) return false;
		const cover = background ? keyOf(background) : null;
		if (cover) {
			const plan = await command("plan", { used: [cover] });
			await download(plan.used, 1, "default");
		}
		const base = location.pathname.replace(/[^/]+\/?$/, "");
		const status = await fetch(`${base}api/status`, { cache: "no-store" })
			.then((response) => response.json())
			.catch(() => null);
		const id = typeof status?.world === "string" ? status.world : null;
		await command("world", { id, title, cover });
		return true;
	}

	async function onLoginPage() {
		if (/\/join\/?$/.test(location.pathname)) {
			void (async () => {
				for (let i = 0; i < 40 && !(await describe()); i++) await sleep(500);
			})().catch((error) => console.warn(error));
		}
		const { check: items } = await command("code");
		await check(items, 24);
	}

	async function onGamePage() {
		while (!window.game?.ready) await sleep(500);
		await sleep(3000);

		await describe();
		const known = new Set();
		let announced = false;
		let world = config.world ? await worldFiles() : [];
		for (;;) {
			const batch = [...used].filter((key) => !known.has(key));
			for (const key of batch) known.add(key);
			if (batch.length || world.length) {
				const plan = await command("plan", { used: batch, world });
				const inUse = new Set(batch);
				const changed = await check(plan.check, 6);
				// Only media can have been shown in an old version, code is checked before its use.
				if (!announced && changed.some((key) => inUse.has(key) && FILE.test(key))) {
					announced = true;
					window.ui?.notifications?.info(
						"Ascandir FLC: Auf dem Server wurden Bilder oder Sounds geändert. Mit F5 siehst du die neue Fassung.",
						{ permanent: true }
					);
				}
				// Just loaded by the page, so most of it comes out of the browser's own cache.
				await download(plan.used, 6, "force-cache");
				// Kind to the server: the others are playing on it.
				await download(plan.world, 3, "default");
				world = [];
			}
			await sleep(20000);
			if (uploaded) {
				uploaded = false;
				known.clear();
				failed.clear();
				if (config.world) world = await worldFiles();
			}
		}
	}

	const start = () => {
		const isGame = /\/game\/?$/.test(location.pathname);
		(isGame ? onGamePage() : onLoginPage()).catch((error) => console.warn(error));
	};
	if (document.readyState === "complete") start();
	else window.addEventListener("load", start, { once: true });
})();
