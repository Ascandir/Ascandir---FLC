// Stands in for GitHub with one release: `node github.mjs <version> <file> <certificate> <key>`.
// The names of GitHub have to lead here, and the certificate has to be trusted.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import https from "node:https";
import { basename } from "node:path";

const [version, path, cert, key] = process.argv.slice(2);
const content = readFileSync(path);
const name = basename(path);
const hash = createHash("sha256").update(content).digest("hex");
const downloads = `/Ascandir/Ascandir---Foundry-Browser/releases/download/v${version}/`;
const release = {
	tag_name: `v${version}`,
	html_url: `https://github.com/Ascandir/Ascandir---Foundry-Browser/releases/tag/v${version}`,
	body: "- **Probe:** Diese Version kommt vom nachgebauten GitHub.",
	assets: [
		{
			name,
			size: content.length,
			digest: `sha256:${hash}`,
			browser_download_url: `https://github.com${downloads}${name}`
		}
	]
};

https
	.createServer({ cert: readFileSync(cert), key: readFileSync(key) }, (request, response) => {
		const url = `${request.headers.host}${request.url}`;
		console.log("github:", url);
		const send = (type, body) => response.writeHead(200, { "content-type": type }).end(body);
		if (url === "api.github.com/repos/Ascandir/Ascandir---Foundry-Browser/releases/latest") {
			send("application/json", JSON.stringify(release));
		} else if (url.startsWith(`github.com${downloads}`)) {
			const file = basename(request.url);
			response.writeHead(302, { location: `https://objects.githubusercontent.com/${file}` }).end();
		} else if (url === `objects.githubusercontent.com/${name}`) {
			send("application/octet-stream", content);
		} else if (url === "objects.githubusercontent.com/SHA256SUMS") {
			send("text/plain", `${"0".repeat(64)}  something-else\n${hash}  ${name}\n`);
		} else response.writeHead(404).end();
	})
	.listen(443, "127.0.0.1", () => console.log("github: ready"));
