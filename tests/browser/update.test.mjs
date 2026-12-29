// Updates the installed app with a click, from the stand-in for GitHub:
// `node update.test.mjs <program> <expected version>`.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { click, screenshot, wait, windows } from "./desktop.mjs";

const [program, expected] = process.argv.slice(2);
const TITLE = "Ascandir FLC";
const UNINSTALL = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Ascandir FLC";

function read(command, args) {
	try {
		return String(execFileSync(command, args, { stdio: ["ignore", "pipe", "ignore"] })).trim();
	} catch {
		return "";
	}
}
const installed = () =>
	windows
		? read("reg", ["query", UNINSTALL, "/v", "DisplayVersion"]).split(/\s+/).at(-1)
		: read("pacman", ["-Q", "ascandir-flc"]).split(" ").at(-1).split("-")[0];
/** The ids of the app's main processes. Chromium's helpers have a `--type`. */
const running = () =>
	windows
		? [
				...read("tasklist", ["/FI", `IMAGENAME eq ${program.split("\\").at(-1)}`, "/NH"]).matchAll(
					/\.exe\s+(\d+)/g
				)
			].map(([, id]) => Number(id))
		: read("pgrep", ["-af", "ascandir-flc"])
				.split("\n")
				.filter((line) => /^\d+ \S*\/ascandir-flc( |$)/.test(line) && !line.includes("--type="))
				.map((line) => parseInt(line));

async function until(what, test, seconds) {
	for (let i = 0; i < seconds * 2; i++) {
		if (test()) return console.log(`${what}: ok`);
		await wait(500);
	}
	screenshot("update-fehler");
	throw new Error(`Not reached: ${what} (${installed()}, ${running()})`);
}

const before = installed();
assert.notEqual(before, expected);
const helper = windows ? undefined : spawn("openbox", { stdio: "ignore" });
const app = spawn(program, { stdio: "inherit" });
try {
	await wait(12000);
	click(TITLE, 130, -41);
	await wait(1500);
	screenshot("update-1-angebot");
	click(TITLE, 856, 171);
	await wait(700);
	screenshot("update-2-laeuft");
	await until("old version ended", () => app.exitCode !== null, 120);
	await until("new version installed", () => installed() === expected, 120);
	await until("app started again", () => running().some((id) => id !== app.pid), 60);
	await wait(10000);
	screenshot("update-3-danach");
	const ids = running();
	console.log(`${before} -> ${installed()}, running:`, ids);
	assert.equal(ids.length, 1);
	assert.notEqual(ids[0], app.pid);
	console.log("ok");
} finally {
	helper?.kill();
	for (const id of running()) process.kill(id);
}
process.exit();
