import { writable } from "svelte/store"

export const requestedSong = writable<string | null>(null)
