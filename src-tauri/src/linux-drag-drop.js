// Linux: drags within the page, like an actor from the sidebar onto the map.
//
// Chromium runs drags in a message loop of their own, which returns at once in the way CEF is
// embedded here: every drag ends right after it started (tauri-apps/tauri#16131). So this takes
// over from the browser when a drag starts, follows the mouse and tells the page about it with the
// usual events. Files and pictures from other programs are not affected, they arrive as real drags
// (see x11_bridge.rs).
(() => {
	const TICK = 50;
	let drag = null;

	function send(type, target, position, options = {}) {
		const event = new DragEvent(type, {
			bubbles: true,
			cancelable: type !== "dragend" && type !== "dragleave",
			composed: true,
			dataTransfer: drag.data,
			clientX: position.clientX,
			clientY: position.clientY,
			screenX: position.screenX,
			screenY: position.screenY,
			ctrlKey: position.ctrlKey,
			shiftKey: position.shiftKey,
			altKey: position.altKey,
			metaKey: position.metaKey,
			...options
		});
		target.dispatchEvent(event);
		return event.defaultPrevented;
	}

	// The picture that follows the mouse. The page may bring its own, even one that is not part of
	// the document.
	function createGhost(source, position) {
		const image = drag.image?.element ?? source;
		const box = image.isConnected ? image.getBoundingClientRect() : null;
		const ghost = image.cloneNode(true);
		if (image instanceof HTMLCanvasElement) ghost.getContext("2d")?.drawImage(image, 0, 0);
		const style = getComputedStyle(image);
		const offset = drag.image ?? {
			x: position.clientX - box.left,
			y: position.clientY - box.top
		};
		ghost.removeAttribute("id");
		Object.assign(ghost.style, {
			position: "fixed",
			inset: "auto",
			left: `${-offset.x}px`,
			top: `${-offset.y}px`,
			margin: "0",
			zIndex: "2147483647",
			pointerEvents: "none",
			opacity: "0.75",
			transition: "none",
			animation: "none"
		});
		if (box?.width) {
			Object.assign(ghost.style, {
				boxSizing: "border-box",
				width: `${box.width}px`,
				height: `${box.height}px`,
				color: style.color,
				font: style.font,
				listStyle: "none"
			});
		}
		return ghost;
	}

	function moveGhost({ clientX, clientY }) {
		drag.ghost.style.transform = `translate(${clientX}px, ${clientY}px)`;
	}

	function update(position) {
		if (!drag) return;
		drag.position = position;
		const target = document.elementFromPoint(position.clientX, position.clientY);
		if (target !== drag.target) {
			const previous = drag.target;
			drag.target = target;
			if (target) send("dragenter", target, position, { relatedTarget: previous });
			if (previous?.isConnected) send("dragleave", previous, position, { relatedTarget: target });
		}
		if (!drag) return;
		drag.accepted = Boolean(target) && send("dragover", target, position);
		document.documentElement.style.cursor = drag.accepted ? "grabbing" : "no-drop";
	}

	function finish(position, dropped) {
		if (!drag) return;
		clearInterval(drag.timer);
		document.documentElement.style.cursor = drag.cursor;
		drag.ghost.remove();
		const { target, source, accepted } = drag;
		const success = dropped && accepted && target?.isConnected;
		if (success) {
			if (drag.data.dropEffect === "none") drag.data.dropEffect = "move";
			send("drop", target, position);
		} else {
			if (target?.isConnected) send("dragleave", target, position);
			drag.data.dropEffect = "none";
		}
		if (source.isConnected) send("dragend", source, position);
		drag = null;
	}

	window.addEventListener(
		"dragstart",
		(event) => {
			// Only the browser's own event. The one sent below has to reach the page.
			if (!event.isTrusted) return;
			const [origin] = event.composedPath();
			const source = origin instanceof Element ? origin : origin.parentElement;
			event.preventDefault();
			event.stopImmediatePropagation();
			if (!source || drag) return;

			// What the browser already put in: the address of a link or picture, or selected text.
			const data = new DataTransfer();
			for (const type of event.dataTransfer.types) {
				if (type !== "Files") data.setData(type, event.dataTransfer.getData(type));
			}
			drag = { data, source, target: null, accepted: false, image: null };
			data.setDragImage = (element, x, y) => {
				drag.image = { element, x, y };
			};

			if (send("dragstart", source, event)) {
				drag = null;
				return;
			}
			drag.cursor = document.documentElement.style.cursor;
			drag.ghost = createGhost(source, event);
			document.body.append(drag.ghost);
			moveGhost(event);
			// The page saw the button go down and will not see it come up again.
			source.dispatchEvent(new PointerEvent("pointercancel", { bubbles: true }));
			// Like the browser, also while the mouse rests: pages scroll or highlight with it.
			drag.timer = setInterval(() => drag?.position && update(drag.position), TICK);
		},
		true
	);

	const swallow = (event) => {
		if (!drag || !event.isTrusted) return false;
		event.stopImmediatePropagation();
		return true;
	};
	const listen = (types, listener) => {
		for (const type of types) window.addEventListener(type, listener, true);
	};

	listen(["pointermove", "mouseover", "mouseout", "pointerover", "pointerout"], swallow);
	listen(["mousemove"], (event) => {
		if (!swallow(event)) return;
		// Let go outside of the window.
		if (!(event.buttons & 1)) return finish(event, false);
		moveGhost(event);
		update(event);
	});
	listen(["pointerup"], swallow);
	listen(["mouseup"], (event) => {
		if (!swallow(event) || event.button !== 0) return;
		update(event);
		finish(event, true);
		// A drag is not a click.
		const click = (after) => after.isTrusted && after.stopImmediatePropagation();
		window.addEventListener("click", click, { capture: true, once: true });
		setTimeout(() => window.removeEventListener("click", click, true));
	});
	listen(["selectstart"], (event) => drag && event.preventDefault());
	listen(["keydown"], (event) => {
		if (drag && event.key === "Escape") {
			event.preventDefault();
			event.stopImmediatePropagation();
			finish(drag.position ?? event, false);
		}
	});
	window.addEventListener("blur", () => drag?.position && finish(drag.position, false));
})();
