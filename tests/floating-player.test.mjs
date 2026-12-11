import test from "node:test"
import assert from "node:assert/strict"
import { floatingPlayerController } from "../src/lib/floating-player.ts"

function fakeWindow(maximized = false) {
  const calls = []
  const size = { type: "Physical", width: 1200, height: 800 }
  const position = { type: "Physical", x: 100, y: 80 }
  const win = {
    innerSize: async () => size,
    outerPosition: async () => position,
    isMaximized: async () => maximized,
    isAlwaysOnTop: async () => false,
    isDecorated: async () => true,
  }
  for (const method of ["setDecorations", "setShadow", "setAlwaysOnTop", "setMinSize", "setSize", "setPosition", "maximize", "unmaximize"]) {
    win[method] = async value => { calls.push([method, value]) }
  }
  return { win, calls, size, position }
}

test("floating player reduces the native window, pins it, then restores its size and position", async () => {
  const { win, calls, size, position } = fakeWindow()
  const controller = floatingPlayerController(win)
  await controller.enter()
  assert.equal(calls.find(([name]) => name === "setSize")[1].width, 400)
  assert.equal(calls.find(([name]) => name === "setSize")[1].height, 250)
  assert.deepEqual(calls.at(-1), ["setAlwaysOnTop", true])
  assert.ok(calls.some(([name, value]) => name === "setDecorations" && value === false))
  await controller.restore()
  assert.ok(calls.some(([name, value]) => name === "setDecorations" && value === true))
  assert.ok(calls.some(([name, value]) => name === "setAlwaysOnTop" && value === false))
  assert.ok(calls.some(([name, value]) => name === "setSize" && value === size))
  assert.deepEqual(calls.at(-1), ["setPosition", position])
})

test("restoring a previously maximized player maximizes it again", async () => {
  const { win, calls } = fakeWindow(true)
  const controller = floatingPlayerController(win)
  await controller.enter()
  assert.equal(calls[0][0], "unmaximize")
  await controller.restore()
  assert.equal(calls.at(-1)[0], "maximize")
})

test("a failed compact resize rolls back native window state", async () => {
  const { win, calls, size } = fakeWindow()
  const setSize = win.setSize
  let fail = true
  win.setSize = async value => {
    if (fail) { fail = false; throw new Error("resize failed") }
    await setSize(value)
  }
  const controller = floatingPlayerController(win)
  await assert.rejects(controller.enter(), /resize failed/)
  assert.ok(calls.some(([name, value]) => name === "setSize" && value === size))
})
