// Starts the installed app against the stand-in server and watches from the server's side what the
// cache does: `node app.test.mjs <program> <data directory>`. The pages report back what they saw.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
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
	for (const [command, result] of Object.entries(report.attacks)) {
		assert.match(result, /^refused/, `a web page must not reach ${command}`);
	}
	screenshot("1-spiel");

	// A picture dragged in from the file manager, as for a new token.
	if (!windows) {
		const picture = new URL("covers/wald.webp", import.meta.url).pathname;
		helpers.push(spawn("python3", [join(here, "drag-source.py"), picture], { stdio: "inherit" }));
		await wait(2000);
		const mouse = (...args) => execFileSync("xdotool", args.map(String));
		mouse("mousemove", 60, 30, "mousedown", 1);
		for (let step = 1; step <= 20; step++) {
			await wait(60);
			mouse("mousemove", 60 + step * 37, 30 + step * 25);
		}
		await wait(500);
		mouse("mouseup", 1);
		await until("picture dropped", () => reports().some((r) => r.drop), 20);
		const { drop } = reports().find((r) => r.drop);
		console.log("dropped:", drop);
		assert.equal(drop.name, "wald.webp");
		assert.equal(drop.size, readFileSync(picture).length);
		assert.equal(drop.upload, "ok");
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
	console.log("ok");
} finally {
	app?.kill();
	for (const helper of helpers) helper.kill();
	foundry.close();
	setTimeout(() => process.exit(), 2000).unref();
}
