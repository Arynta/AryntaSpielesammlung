// Prüft den Startcode der Webseite: node --test app/test/web/bootstrap.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import vm from "node:vm";

const source = readFileSync(new URL("../../web/flutter_bootstrap.js", import.meta.url), "utf8")
  // Platzhalter, die erst "flutter build web" ersetzt
  .replace(/\{\{\w+\}\}/g, "");

function openPage({ framed }) {
  const page = { started: false, body: [], loading: true, listeners: {} };
  const element = () => ({ style: {} });
  const self = { addEventListener: (name, run) => (page.listeners[name] = run) };
  Object.assign(self, { self, top: framed ? {} : self });
  vm.runInNewContext(source, {
    window: self,
    location: { href: "https://arynta.example/?raum=K7QX" },
    document: {
      createElement: element,
      getElementById: (id) => (id === "start" ? { remove: () => (page.loading = false) } : null),
      head: { append() {} },
      body: { append: (child) => page.body.push(child) },
    },
    _flutter: {
      buildConfig: { builds: [{ compileTarget: "dart2js" }] },
      loader: { load: () => (page.started = true) },
    },
  });
  return page;
}

test("Die App startet auf der eigenen Seite", () => {
  const page = openPage({ framed: false });
  assert.equal(page.started, true);
  assert.equal(page.body.length, 0);
});

test("Die Ladeanzeige steht da, bis die App das erste Bild zeigt", () => {
  const html = readFileSync(new URL("../../web/index.html", import.meta.url), "utf8");
  assert.match(html, /id="start"[\s\S]*Lädt/);
  const page = openPage({ framed: false });
  assert.equal(page.loading, true);
  page.listeners["flutter-first-frame"]();
  assert.equal(page.loading, false);
});

test("In eine fremde Seite eingebettet startet die App nicht und zeigt nur einen Link", () => {
  const page = openPage({ framed: true });
  assert.equal(page.started, false);
  assert.equal(page.body.length, 1);
  assert.equal(page.body[0].href, "https://arynta.example/?raum=K7QX");
  assert.equal(page.body[0].target, "_blank");
  assert.equal(page.loading, false);
});
