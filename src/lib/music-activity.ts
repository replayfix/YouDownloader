import { writable } from "svelte/store"
export const musicActivity = writable({ playing: false, energy: 0, phase: 0 })
