// Starts the installed app against the stand-in server and watches from the server's side what the
// cache does: `node app.test.mjs <program>`. The pages report back what they saw.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { startFoundry } from "./foundry.mjs";

const foundry = await startFoundry({ port: 30123, latency: 40, remoteControlled: true });
const code = 60 * 6;
const app = spawn(process.argv[2], ["--join", `${foundry.url}/join`], { stdio: "inherit" });
let exited = false;
app.on("exit", (status) => ((exited = true), console.log("app ended", status)));

const count = (test) => foundry.log.filter(test).length;
async function until(what, test, seconds = 90) {
	for (let i = 0; i < seconds * 10; i++) {
		if (test()) return console.log(`${what}: ok`);
		if (exited) break;
		await new Promise((resolve) => setTimeout(resolve, 100));
	}
	screenshot("fehler");
	console.log(
		foundry.log.slice(-15),
		count((r) => r.status === 200),
		count((r) => r.status === 304)
	);
	throw new Error(`Not reached: ${what}`);
}
function screenshot(name) {
	try {
		if (process.platform === "win32") {
			const script = `Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[System.Windows.Forms.SystemInformation]::VirtualScreen; $i=New-Object System.Drawing.Bitmap $b.Width,$b.Height; [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size); $i.Save("$PWD\\shots\\${name}.png")`;
			execFileSync("powershell", ["-Command", script]);
		} else execFileSync("import", ["-window", "root", `shots/${name}.png`]);
	} catch (error) {
		console.error("no screenshot:", error.message);
	}
}
const reports = () => foundry.log.filter((entry) => entry.report);

try {
	await until("login page opened", () => count((r) => r.path === "/join") === 1);
	// First visit: everything comes from the server and is stored.
	foundry.go("/game");
	await until("game loaded", () => reports().length === 1);
	await until(
		"unvisited map loaded",
		() => count((r) => r.path.endsWith("unvisited.webm") && r.status === 200) > 0
	);
	await new Promise((resolve) => setTimeout(resolve, 8000));
	screenshot("1-spiel");

	// Second visit: the login page compares the code, the game then needs the server no more.
	foundry.log.length = 0;
	foundry.go("/join");
	await until("code compared", () => count((r) => r.status === 304) >= code);
	await new Promise((resolve) => setTimeout(resolve, 1000));
	foundry.log.length = 0;
	foundry.go("/game");
	await until("game loaded again", () => reports().length === 1);
	const [{ report }] = reports();
	const requested = foundry.log.filter((r) => !r.report && !r.path.startsWith("/test/"));
	console.log("second visit:", report, requested.length, "request(s)");
	assert.deepEqual(
		requested.map((r) => r.path),
		["/game"]
	);
	assert.equal(report.loaded, 240);
	assert.deepEqual(report.range, { status: 206, bytes: "ok", tail: "ok" });
	for (const [command, result] of Object.entries(report.attacks)) {
		assert.match(result, /^refused/, `a web page must not reach ${command}`);
	}
	screenshot("2-spiel-aus-speicher");

	// An updated module arrives right away.
	foundry.set("/modules/m59/c.mjs", "text/javascript", "window.loaded++; window.version = 2;", 2);
	foundry.log.length = 0;
	foundry.go("/join");
	await until("code compared again", () => count((r) => r.status === 304) >= code - 1);
	await new Promise((resolve) => setTimeout(resolve, 1000));
	foundry.log.length = 0;
	foundry.go("/game");
	await until("game loaded after update", () => reports().length === 1);
	assert.equal(reports()[0].report.version, 2);
	console.log("ok");
} finally {
	app.kill();
	foundry.close();
	setTimeout(() => process.exit(), 2000).unref();
}
