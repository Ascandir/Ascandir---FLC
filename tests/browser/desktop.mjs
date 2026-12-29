// Mouse, windows and screenshots for the tests of the installed app.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

export const windows = process.platform === "win32";
export const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
export const mouse = (...args) => execFileSync("xdotool", args.map(String));

const powershell = (script) => String(execFileSync("powershell", ["-Command", script]));
const USER32 = `Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Mouse {
	public struct Rect { public int Left, Top, Right, Bottom; }
	[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
	[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string type, string title);
	[DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr window, out Rect rect);
	[DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr window, ref Rect point);
	[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
	[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
	[DllImport("user32.dll")] public static extern void mouse_event(uint what, int x, int y, uint data, UIntPtr extra);
}
"@
[void][Mouse]::SetProcessDPIAware()
`;

export function windowId(name) {
	return String(execFileSync("xdotool", ["search", "--onlyvisible", "--name", name]))
		.trim()
		.split("\n")
		.at(-1);
}

/** Position and size of a window without the frame around it. */
export function geometry(name) {
	const values = String(execFileSync("xdotool", ["getwindowgeometry", "--shell", windowId(name)]));
	const read = (key) => Number(values.match(new RegExp(`${key}=(-?\\d+)`))[1]);
	return { x: read("X"), y: read("Y"), width: read("WIDTH"), height: read("HEIGHT") };
}

/** Clicks into the window with exactly this title. Negative numbers count from the far edge. */
export function click(title, x, y) {
	if (!windows) {
		const window = geometry(`^${title}$`);
		const left = window.x + x + (x < 0 ? window.width : 0);
		const top = window.y + y + (y < 0 ? window.height : 0);
		return mouse("mousemove", left, top, "click", 1);
	}
	console.log(
		powershell(`${USER32}
$window = [Mouse]::FindWindow([NullString]::Value, "${title}")
$size = New-Object Mouse+Rect; [void][Mouse]::GetClientRect($window, [ref]$size)
$at = New-Object Mouse+Rect; [void][Mouse]::ClientToScreen($window, [ref]$at)
$x = $at.Left + ${x}; if (${x} -lt 0) { $x += $size.Right }
$y = $at.Top + ${y}; if (${y} -lt 0) { $y += $size.Bottom }
[void][Mouse]::SetForegroundWindow($window)
[void][Mouse]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 300
[Mouse]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Mouse]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
"click at $x, $y in a window of $($size.Right) x $($size.Bottom)"`)
	);
}

/** Saves the screen, and prints it so that it can be looked at from the log alone. */
export function screenshot(name) {
	const file = `shots/${name}.jpg`;
	try {
		if (windows) {
			powershell(
				`Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[System.Windows.Forms.SystemInformation]::VirtualScreen; $i=New-Object System.Drawing.Bitmap $b.Width,$b.Height; [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size); $i.Save("$PWD\\shots\\${name}.jpg",[System.Drawing.Imaging.ImageFormat]::Jpeg)`
			);
		} else execFileSync("import", ["-window", "root", "-quality", "70", file]);
		console.log(`SHOT ${name} ${readFileSync(file).toString("base64")}`);
	} catch (error) {
		console.error("no screenshot:", error.message);
	}
}
