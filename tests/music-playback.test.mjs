import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"

test("Windows audio asset URLs are permitted by the media policy", () => {
  const config = JSON.parse(readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"))
  const media = config.app.security.csp.split(";").find(directive => directive.trim().startsWith("media-src "))
  assert.ok(media?.trim().split(/\s+/).includes("http://asset.localhost"))
  assert.equal(config.app.security.assetProtocol.enable, true)
})
