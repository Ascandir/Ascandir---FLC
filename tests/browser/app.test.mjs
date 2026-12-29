// Starts the installed app against the stand-in server and watches from the server's side what the
// cache does: `node app.test.mjs <program> <data directory>`. The pages report back what they saw.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { startFoundry } from "./foundry.mjs";

const [program, data] = process.argv.slice(2);
const here = new URL(".", import.meta.url).pathname;
const windows = process.platform === "win32";
const foundry = await startFoundry({ port: 30123, latency: 40, remoteControlled: true });
const code = 60 * 6;
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

mkdirSync(data, { recursive: true });
const server = { id: "test", label: "Testrunde", url: foundry.url, order: 0 };
writeFileSync(join(data, "servers.json"), JSON.stringify({ servers: [server] }));

const helpers = [];
let app;
let exited;
function launch(...args) {
	exited = false;
	app = spawn(program, args, { stdio: "inherit" });
	app.on("exit", (status) => {
		exited = true;
		console.log("app ended", status);
	});
}

const count = (test) => foundry.log.filter(test).length;
const reports = () => foundry.log.filter((entry) => entry.report).map(({ report }) => report);

async function until(what, test, seconds = 90) {
	for (let i = 0; i < seconds * 10; i++) {
		if (test()) return console.log(`${what}: ok`);
		if (exited) break;
		await wait(100);
	}
	screenshot("fehler");
	console.log(foundry.log.slice(-15));
	throw new Error(`Not reached: ${what}`);
}

const mouse = (...args) => execFileSync("xdotool", args.map(String));

/** Position and size of a window without the frame around it. */
function geometry(name) {
	const id = String(execFileSync("xdotool", ["search", "--onlyvisible", "--name", name]))
		.trim()
		.split("\n")
		.at(-1);
	const values = String(execFileSync("xdotool", ["getwindowgeometry", "--shell", id]));
	const read = (key) => Number(values.match(new RegExp(`${key}=(-?\\d+)`))[1]);
	return { x: read("X"), y: read("Y"), width: read("WIDTH"), height: read("HEIGHT") };
}

/** Whether the desktop can tell which program a window belongs to. */
function checkIdentity(name) {
	const id = String(execFileSync("xdotool", ["search", "--onlyvisible", "--name", name]))
		.trim()
		.split("\n")
		.at(-1);
	const names = ["WM_CLASS", "_KDE_NET_WM_DESKTOP_FILE", "_GTK_APPLICATION_ID"];
	const properties = String(execFileSync("xprop", ["-id", id, ...names]));
	console.log(properties);
	assert.match(properties, /WM_CLASS\(STRING\) = "ascandir-flc", "ascandir-flc"/i);
	assert.match(properties, /_KDE_NET_WM_DESKTOP_FILE\(UTF8_STRING\) = "ascandir-flc"/);
	const entry = readFileSync("/usr/share/applications/ascandir-flc.desktop", "utf8");
	assert.match(entry, /^StartupWMClass=ascandir-flc$/m);
	const [, icon] = entry.match(/^Icon=(.+)$/m);
	assert.ok(existsSync(`/usr/share/icons/hicolor/128x128/apps/${icon}.png`), `icon ${icon}`);
}

/** Whether Chromium's window is inside the window, in full size. */
function hasBrowser(name) {
	const id = String(execFileSync("xdotool", ["search", "--onlyvisible", "--name", name]))
		.trim()
		.split("\n")
		.at(-1);
	const tree = String(execFileSync("xwininfo", ["-id", id, "-tree"]));
	return tree.split("\n").filter((line) => /0x\w+ .* \d{3,}x\d{3,}\+/.test(line)).length >= 2;
}

async function drag([fromX, fromY], [toX, toY]) {
	mouse("mousemove", fromX, fromY);
	await wait(200);
	mouse("mousedown", 1);
	const steps = 20;
	for (let step = 1; step <= steps; step++) {
		await wait(60);
		const part = step / steps;
		mouse(
			"mousemove",
			Math.round(fromX + (toX - fromX) * part),
			Math.round(fromY + (toY - fromY) * part)
		);
	}
	await wait(700);
	mouse("mouseup", 1);
}

/** Saves the screen, and prints it so that it can be looked at from the log alone. */
function screenshot(name) {
	const file = `shots/${name}.jpg`;
	try {
		if (windows) {
			const script = `Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[System.Windows.Forms.SystemInformation]::VirtualScreen; $i=New-Object System.Drawing.Bitmap $b.Width,$b.Height; [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size); $i.Save("$PWD\\shots\\${name}.jpg",[System.Drawing.Imaging.ImageFormat]::Jpeg)`;
			execFileSync("powershell", ["-Command", script]);
		} else execFileSync("import", ["-window", "root", "-quality", "70", file]);
		console.log(`SHOT ${name} ${readFileSync(file).toString("base64")}`);
	} catch (error) {
		console.error("no screenshot:", error.message);
	}
}

try {
	if (!windows) helpers.push(spawn("openbox", { stdio: "ignore" }));
	launch("--join", `${foundry.url}/join`);
	await until("login page opened", () => count((r) => r.path === "/join") === 1);

	// First visit: everything comes from the server and is stored. The page uploads a picture in the
	// end, after which all pictures are compared with the server again.
	foundry.go("/game");
	await until("game loaded", () => reports().length === 1);
	const video = (status) => (r) => r.path.endsWith("unvisited.webm") && r.status === status;
	await until("unvisited map loaded", () => count(video(200)) > 0);
	await until("pictures compared after the upload", () => count(video(304)) > 0);
	await wait(5000);

	// Second visit: the login page compares the code, the game then needs the server no more.
	foundry.log.length = 0;
	foundry.go("/join");
	await until("code compared", () => count((r) => r.status === 304) >= code);
	await wait(1000);
	foundry.log.length = 0;
	foundry.go("/game");
	await until("game loaded again", () => reports().length === 1);
	const [report] = reports();
	const requested = foundry.log
		.filter((r) => !r.report && !/^\/(test\/|api\/|upload|worlds\/w\/tokens\/)/.test(r.path))
		.map((r) => r.path);
	console.log("second visit:", report, requested.length, "request(s)");
	assert.deepEqual(requested, ["/game"]);
	assert.equal(report.loaded, 240);
	assert.deepEqual(report.range, { status: 206, bytes: "ok", tail: "ok" });
	assert.equal(report.uploaded, "ok");
	// The login made in the Foundry window also opens the way for the question who is there.
	const answered = (r) => r.path === "/api/status" && r.status === 200;
	await until("status behind a login", () => count(answered) > 0);
	for (const [command, result] of Object.entries(report.attacks)) {
		assert.match(result, /^refused/, `a web page must not reach ${command}`);
	}
	screenshot("1-spiel");

	if (!windows) {
		checkIdentity("^Foundry VTT");

		// Pictures dragged in from a file manager, as for a new token.
		const picture = new URL("covers/wald.webp", import.meta.url).pathname;
		const window = geometry("^Foundry VTT");
		const target = [window.x + 700, window.y + 400];
		for (const source of ["drag-source.py", "drag-qt.py"]) {
			const helper = spawn("python3", [join(here, source), picture], { stdio: "inherit" });
			helpers.push(helper);
			await wait(2500);
			const before = reports().length;
			await drag([60, 30], target);
			await until(`picture dropped from ${source}`, () => reports().length > before, 15);
			const { drop } = reports().at(-1);
			console.log("dropped:", drop);
			assert.equal(drop.name, "wald.webp");
			assert.equal(drop.size, readFileSync(picture).length);
			assert.equal(drop.upload, "ok");
			helper.kill();
			await wait(500);
		}
		// Within Foundry, like an actor from the sidebar onto the map.
		const before = reports().length;
		await drag([window.x + 90, window.y + 330], target);
		await until("actor dropped", () => reports().length > before, 15);
		assert.deepEqual(reports().at(-1).drop, { text: "Actor.1" });

		// Typing, and the clipboard in both directions.
		const clipboard = spawn("xclip", ["-selection", "clipboard", "-quiet"]);
		clipboard.stdin.end("Text aus dem Editor");
		helpers.push(clipboard);
		await wait(1000);
		mouse("mousemove", window.x + 500, window.y + 65, "click", 1);
		await wait(500);
		mouse("key", "a");
		mouse("key", "ctrl+v");
		const pasted = "aText aus dem Editor";
		await until("typed and pasted", () => reports().at(-1).typed === pasted, 10);
		mouse("key", "ctrl+a");
		mouse("key", "ctrl+c");
		await wait(1000);
		const copied = execFileSync("xclip", ["-selection", "clipboard", "-o"], { timeout: 5000 });
		assert.equal(String(copied), pasted);
	}

	// An updated module arrives right away.
	foundry.set("/modules/m59/c.mjs", "text/javascript", "window.loaded++; window.version = 2;", 2);
	foundry.log.length = 0;
	foundry.go("/join");
	await until("code compared again", () => count((r) => r.status === 304) >= code - 1);
	await wait(1000);
	foundry.log.length = 0;
	foundry.go("/game");
	await until("game loaded after update", () => reports().length === 1);
	assert.equal(reports()[0].version, 2);

	// Started without a server, the app shows the world played last.
	await wait(6000);
	app.kill();
	await wait(3000);
	launch();
	await wait(10000);
	assert.equal(exited, false);
	screenshot("2-start");

	// The task bar finds icon and menu entry by this name.
	if (!windows) checkIdentity("^Ascandir FLC$");

	// Windows used to stay black now and then.
	if (!windows) {
		for (let start = 1; start <= 15; start++) {
			app.kill("SIGKILL");
			await wait(800);
			foundry.log.length = 0;
			launch("--join", `${foundry.url}/join`);
			await until(`start ${start}`, () => count((r) => r.path === "/join") > 0, 30);
			await wait(2500);
			for (const name of ["^Foundry VTT", "^Ascandir FLC$"]) {
				assert.ok(hasBrowser(name), `${name} shows its page`);
			}
		}
		app.kill("SIGKILL");
		await wait(1000);
		launch();
		await wait(6000);
	}

	// The window's own title bar.
	if (!windows) {
		const name = "^Ascandir FLC$";
		const start = geometry(name);
		await drag([start.x + 500, start.y + 20], [start.x + 560, start.y + 60]);
		await wait(1000);
		const moved = geometry(name);
		console.log("moved:", start, moved);
		assert.ok(moved.x > start.x && moved.y > start.y, "can be moved");
		await drag(
			[moved.x + moved.width - 2, moved.y + moved.height - 2],
			[moved.x + moved.width + 80, moved.y + moved.height + 60]
		);
		await wait(1000);
		const resized = geometry(name);
		console.log("resized:", resized);
		assert.ok(resized.width > moved.width && resized.height > moved.height, "can be resized");
		const click = async (fromRight) => {
			const { x, y, width } = geometry(name);
			mouse("mousemove", x + width - fromRight, y + 28, "click", 1);
			await wait(1500);
		};
		await click(73);
		console.log("maximized:", geometry(name));
		const [screenWidth] = String(execFileSync("xdotool", ["getdisplaygeometry"])).split(" ");
		assert.equal(geometry(name).width, Number(screenWidth), "can be maximized");
		await click(73);
		assert.equal(geometry(name).width, resized.width, "can be restored");
		await click(33);
		await until("closed", () => exited, 10).catch((error) => {
			if (!exited) throw error;
		});
	}
	console.log("ok");
} finally {
	app?.kill();
	for (const helper of helpers) helper.kill();
	foundry.close();
	setTimeout(() => process.exit(), 2000).unref();
}
