import http from "node:http";
http.createServer((q, r) => {
	if (q.url.startsWith("/log")) { console.log("PAGE", decodeURIComponent(q.url.slice(5))); return r.end(); }
	if (q.url !== "/join") return r.writeHead(404).end();
	r.writeHead(200, { "content-type": "text/html" }).end(`<body style="height:100vh"><script>
	const log = (t) => fetch("/log?" + encodeURIComponent(t));
	let over = 0;
	addEventListener("dragenter", (e) => { e.preventDefault(); over = 0; log("enter " + [...e.dataTransfer.types]); });
	addEventListener("dragover", (e) => { e.preventDefault(); if (!over++) log("over " + e.clientX + "," + e.clientY); });
	addEventListener("drop", (e) => { e.preventDefault(); const f = e.dataTransfer.files[0]; log("DROP " + (f ? f.name + " " + f.size : "nothing")); });
	</script>`);
}).listen(30123, "127.0.0.1");
