// Serialized into the isolated extension world. Reads field structure, never values.
export async function pickLoginField(expectedOrigin, kind, selector, labels) {
  if (window.top !== window || location.origin !== expectedOrigin)
    return { status: "pageChanged" };
  if (!["username", "password"].includes(kind))
    return { status: "pickerFailed" };
  globalThis.__onekeyFieldPickerCancel?.();
  const eligible = (input) => {
    if (
      !(input instanceof HTMLInputElement) ||
      input.getRootNode() !== document ||
      input.disabled ||
      input.readOnly ||
      !input.isConnected ||
      !(kind === "password"
        ? input.type === "password"
        : ["text", "email", "tel"].includes(input.type))
    )
      return false;
    const rect = input.getBoundingClientRect(),
      style = getComputedStyle(input);
    return (
      rect.width >= 4 &&
      rect.height >= 4 &&
      input.getClientRects().length > 0 &&
      style.visibility !== "hidden" &&
      Number(style.opacity) > 0
    );
  };
  const inputs = () => [...document.querySelectorAll("input")].filter(eligible);
  const unique = (css, input) => {
    try {
      const found = document.querySelectorAll(css);
      return found.length === 1 && found[0] === input;
    } catch {
      return false;
    }
  };
  const fits = (css) => new TextEncoder().encode(css).length <= 1024;
  const selectorFor = (input) => {
    const candidates = [];
    if (input.id) candidates.push(`#${CSS.escape(input.id)}`);
    for (const attr of ["name", "data-testid", "autocomplete", "aria-label"]) {
      const text = input.getAttribute(attr);
      if (text && text.length <= 256)
        candidates.push(`input[${attr}="${CSS.escape(text)}"]`);
    }
    for (const css of candidates)
      if (fits(css) && unique(css, input))
        return { selector: css, structural: false };
    const path = [];
    for (let node = input; node instanceof Element; node = node.parentElement) {
      const siblings = node.parentElement
        ? [...node.parentElement.children].filter(
            (n) => n.localName === node.localName,
          )
        : [node];
      path.unshift(
        `${node.localName}:nth-of-type(${siblings.indexOf(node) + 1})`,
      );
      if (node !== input && node.id) {
        const css = `#${CSS.escape(node.id)} > ${path.slice(1).join(" > ")}`;
        if (fits(css) && unique(css, input))
          return { selector: css, structural: true };
      }
      const css = path.join(" > ");
      if (fits(css) && unique(css, input))
        return { selector: css, structural: true };
    }
    return null;
  };
  let located = null;
  if (selector !== null) {
    try {
      const matches = [...document.querySelectorAll(selector)].filter(eligible);
      if (matches.length !== 1)
        return { status: matches.length ? "pickerAmbiguous" : "pickerNoMatch" };
      located = matches[0];
    } catch {
      return { status: "pickerInvalidSelector" };
    }
  } else if (!inputs().length) return { status: "pickerNoFields" };

  return new Promise((resolve) => {
    const host = document.createElement("div");
    host.setAttribute("data-onekey-picker", "");
    host.style.cssText =
      "all:initial!important;position:fixed!important;inset:0!important;z-index:2147483647!important;pointer-events:none!important;";
    const root = host.attachShadow({ mode: "closed" });
    const style = new CSSStyleSheet();
    style.replaceSync(
      `:host{color-scheme:light}*{box-sizing:border-box}.panel{pointer-events:auto;position:fixed;bottom:16px;right:16px;max-width:calc(100vw - 32px);width:360px;background:#fff;color:#252136;padding:16px;border:2px solid #784ba3;border-radius:12px;box-shadow:0 4px 24px #0003;font:14px/1.5 system-ui}.panel p{margin:8px 0}.panel button{font:inherit;padding:6px 14px;border:1px solid #784ba3;border-radius:6px;background:#fff;color:#503073;cursor:pointer}.box{position:fixed;border:3px solid #784ba3;background:#784ba318;border-radius:4px;pointer-events:none}.box.hover{border-color:#117765;background:#11776522}.number{position:absolute;top:-20px;left:-3px;background:#503073;color:white;font:12px system-ui;padding:2px 6px;border-radius:3px}`,
    );
    root.adoptedStyleSheets = [style];
    const layer = document.createElement("div"),
      panel = document.createElement("div");
    panel.className = "panel";
    panel.setAttribute("role", "status");
    const title = document.createElement("strong"),
      hint = document.createElement("p"),
      count = document.createElement("p"),
      cancel = document.createElement("button");
    title.textContent = located ? labels.locating : labels.title;
    hint.textContent = labels.hint;
    cancel.textContent = labels.cancel;
    cancel.type = "button";
    panel.append(title, hint, count, cancel);
    root.append(layer, panel);
    document.documentElement.append(host);
    let hover = null,
      finished = false,
      timer,
      refresh;
    const finish = (result) => {
      if (finished) return;
      finished = true;
      clearTimeout(timer);
      clearInterval(refresh);
      document.removeEventListener("click", click, true);
      document.removeEventListener("pointerdown", down, true);
      document.removeEventListener("pointermove", move, true);
      document.removeEventListener("keydown", keydown, true);
      window.removeEventListener("pagehide", changed);
      window.removeEventListener("scroll", draw, true);
      window.removeEventListener("resize", draw);
      host.remove();
      if (globalThis.__onekeyFieldPickerCancel === canceled)
        delete globalThis.__onekeyFieldPickerCancel;
      resolve(result);
    };
    const canceled = () => finish({ status: "pickerCanceled" });
    const changed = () => finish({ status: "pageChanged" });
    const draw = () => {
      if (location.origin !== expectedOrigin || (located && !eligible(located)))
        return changed();
      const targets = located ? [located] : inputs();
      layer.replaceChildren();
      count.textContent = labels.count.replace("{count}", targets.length);
      targets.forEach((input, index) => {
        const box = document.createElement("div"),
          rect = input.getBoundingClientRect();
        box.className = input === hover ? "box hover" : "box";
        Object.assign(box.style, {
          left: `${rect.left}px`,
          top: `${rect.top}px`,
          width: `${rect.width}px`,
          height: `${rect.height}px`,
        });
        const number = document.createElement("span");
        number.className = "number";
        number.textContent = String(index + 1);
        box.append(number);
        layer.append(box);
      });
    };
    const targetOf = (event) =>
      event.composedPath().find((node) => eligible(node));
    const move = (event) => {
      hover = targetOf(event);
      draw();
    };
    const down = (event) => {
      if (event.isTrusted && targetOf(event) && !located) {
        event.preventDefault();
        event.stopImmediatePropagation();
      }
    };
    const click = (event) => {
      if (!event.isTrusted || located) return;
      const input = targetOf(event);
      if (!input) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      if (location.origin !== expectedOrigin) return changed();
      const result = selectorFor(input);
      finish(
        result ? { status: "picked", ...result } : { status: "pickerFailed" },
      );
    };
    const keydown = (event) => {
      if (event.isTrusted && event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        canceled();
      }
    };
    cancel.addEventListener("click", (event) => {
      if (event.isTrusted) canceled();
    });
    document.addEventListener("click", click, true);
    document.addEventListener("pointerdown", down, true);
    document.addEventListener("pointermove", move, true);
    document.addEventListener("keydown", keydown, true);
    window.addEventListener("pagehide", changed);
    window.addEventListener("scroll", draw, true);
    window.addEventListener("resize", draw);
    globalThis.__onekeyFieldPickerCancel = canceled;
    located?.scrollIntoView({ block: "center", inline: "nearest" });
    draw();
    refresh = setInterval(draw, 500);
    timer = setTimeout(
      () => finish({ status: located ? "pickerLocated" : "pickerTimeout" }),
      located ? 4000 : 90000,
    );
  });
}
