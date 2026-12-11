import { LogicalSize, type Window, type PhysicalPosition, type PhysicalSize } from "@tauri-apps/api/window"

type PlayerWindow = Pick<Window, "innerSize" | "outerPosition" | "isMaximized" | "isAlwaysOnTop" | "unmaximize" | "maximize" | "setMinSize" | "setSize" | "setPosition" | "setAlwaysOnTop" | "isDecorated" | "setDecorations" | "setShadow">
type Snapshot = { size: PhysicalSize; position: PhysicalPosition; maximized: boolean; alwaysOnTop: boolean; decorated: boolean }

export function floatingPlayerController(win: PlayerWindow) {
  let snapshot: Snapshot | null = null
  async function restore() {
    if (!snapshot) return
    const previous = snapshot
    await win.setDecorations(previous.decorated)
    await win.setShadow(true)
    await win.setAlwaysOnTop(previous.alwaysOnTop)
    await win.setMinSize(new LogicalSize(640, 480))
    await win.setSize(previous.size)
    await win.setPosition(previous.position)
    if (previous.maximized) await win.maximize()
    snapshot = null
  }
  return {
    async enter() {
      if (snapshot) return
      const [size, position, maximized, alwaysOnTop, decorated] = await Promise.all([win.innerSize(), win.outerPosition(), win.isMaximized(), win.isAlwaysOnTop(), win.isDecorated()])
      snapshot = { size, position, maximized, alwaysOnTop, decorated }
      try {
        if (maximized) await win.unmaximize()
        await win.setDecorations(false)
        await win.setShadow(false)
        await win.setMinSize(new LogicalSize(380, 400))
        await win.setSize(new LogicalSize(440, 460))
        await win.setAlwaysOnTop(true)
      } catch (error) {
        await restore()
        throw error
      }
    },
    restore,
  }
}
