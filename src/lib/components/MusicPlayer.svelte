<script lang="ts">
  import { onMount } from "svelte"
  import { convertFileSrc, invoke, isTauri } from "@tauri-apps/api/core"

  type Song = { path: string; title: string; folder: string }
  let songs = $state<Song[]>([])
  let current = $state<Song | null>(null)
  let cover = $state<string | null>(null)
  let accent = $state("45, 85, 110")
  let query = $state("")
  let message = $state("")
  let loading = $state(false)
  let playing = $state(false)
  let position = $state(0)
  let duration = $state(0)
  let volume = $state(0.8)
  let collapsed = $state(false)
  let audio: HTMLAudioElement
  let generation = 0
  const filtered = $derived(songs.filter(song => (song.title + song.folder).toLowerCase().includes(query.toLowerCase())))

  async function refresh() {
    if (!isTauri() || loading) return
    loading = true
    try {
      songs = await invoke<Song[]>("list_local_music")
      message = ""
    } catch {
      message = "No se pudo leer la carpeta de descargas."
    } finally {
      loading = false
    }
  }

  async function select(song: Song) {
    const request = ++generation
    current = song
    cover = null
    accent = "45, 85, 110"
    position = 0
    duration = 0
    message = ""
    audio.src = convertFileSrc(song.path)
    try {
      await audio.play()
    } catch {
      message = "No se pudo reproducir este archivo."
    }
    try {
      const result = await invoke<string | null>("local_music_cover", { path: song.path })
      if (request === generation) cover = result
    } catch { /* Use the default artwork when no cover is available. */ }
  }

  function colorFromCover(event: Event) {
    const img = event.currentTarget as HTMLImageElement
    const canvas = document.createElement("canvas")
    canvas.width = canvas.height = 16
    const context = canvas.getContext("2d")
    if (!context) return
    context.drawImage(img, 0, 0, 16, 16)
    const pixels = context.getImageData(0, 0, 16, 16).data
    let red = 0, green = 0, blue = 0, count = 0
    for (let i = 0; i < pixels.length; i += 4) {
      if (pixels[i] + pixels[i + 1] + pixels[i + 2] < 60) continue
      red += pixels[i]; green += pixels[i + 1]; blue += pixels[i + 2]; count++
    }
    if (count) accent = [red, green, blue].map(value => Math.round(value / count)).join(", ")
  }

  async function togglePlayback() {
    if (!current) return
    if (audio.paused) {
      try { await audio.play() } catch { message = "No se pudo reproducir este archivo." }
    } else audio.pause()
  }

  function next(direction: number) {
    const index = songs.findIndex(song => song.path === current?.path)
    const song = songs[index + direction]
    if (song) void select(song)
  }

  function time(seconds: number) {
    if (!Number.isFinite(seconds)) return "0:00"
    return `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`
  }

  onMount(() => {
    collapsed = window.innerWidth < 900
    void refresh()
    const interval = setInterval(refresh, 20000)
    window.addEventListener("focus", refresh)
    return () => {
      clearInterval(interval)
      window.removeEventListener("focus", refresh)
    }
  })
</script>

<aside class="music-panel shrink-0 border-l border-yt-border bg-yt-surface text-yt-text" class:collapsed style={`--album-color: ${accent}`}>
  <div class="flex items-center justify-between gap-2 border-b border-yt-border p-3">
    {#if !collapsed}<h2 class="text-sm font-semibold">Mi música</h2>{/if}
    <button type="button" onclick={() => collapsed = !collapsed} aria-label={collapsed ? "Abrir reproductor" : "Ocultar reproductor"} class="rounded p-1 hover:bg-yt-highlight">
      <span class="material-symbols-outlined">{collapsed ? "music_note" : "chevron_right"}</span>
    </button>
  </div>
  <div class:hidden={collapsed} class="flex min-h-0 flex-1 flex-col">
    <div class="album-space space-y-3 p-4">
      {#if cover}
        <img src={cover} alt="Portada del álbum" onload={colorFromCover} class="mx-auto aspect-square w-36 rounded-xl object-cover shadow-lg" />
      {:else}
        <div class="mx-auto flex aspect-square w-36 items-center justify-center rounded-xl bg-black/15">
          <span class="material-symbols-outlined text-5xl">album</span>
        </div>
      {/if}
      <p class="break-words text-center text-sm font-semibold">{current?.title ?? "Elige una canción"}</p>
      <div class="flex items-center justify-center gap-3">
        <button type="button" aria-label="Canción anterior" onclick={() => next(-1)} disabled={!current} class="disabled:opacity-40"><span class="material-symbols-outlined">skip_previous</span></button>
        <button type="button" aria-label={playing ? "Pausar" : "Reproducir"} onclick={togglePlayback} disabled={!current} class="rounded-full bg-white p-2 text-black shadow disabled:opacity-40"><span class="material-symbols-outlined">{playing ? "pause" : "play_arrow"}</span></button>
        <button type="button" aria-label="Canción siguiente" onclick={() => next(1)} disabled={!current} class="disabled:opacity-40"><span class="material-symbols-outlined">skip_next</span></button>
      </div>
      <input aria-label="Posición de reproducción" type="range" min="0" max={duration || 0} value={position} disabled={!duration} oninput={event => audio.currentTime = Number(event.currentTarget.value)} class="w-full" />
      <div class="flex justify-between text-xs"><span>{time(position)}</span><span>{time(duration)}</span></div>
      <label class="flex items-center gap-2 text-xs">Volumen <input type="range" min="0" max="1" step="0.01" bind:value={volume} aria-label="Volumen" class="min-w-0 flex-1" /></label>
    </div>
    <div class="flex gap-2 p-3">
      <input aria-label="Buscar música descargada" placeholder="Buscar en mi música" bind:value={query} class="min-w-0 flex-1 rounded border border-yt-border bg-yt-bg px-2 py-1 text-sm" />
      <button type="button" onclick={refresh} disabled={loading} aria-label="Actualizar biblioteca"><span class="material-symbols-outlined">refresh</span></button>
    </div>
    <p role="status" class="px-3 text-xs text-yt-text-secondary">{message}</p>
    <div class="min-h-0 flex-1 overflow-y-auto p-2">
      {#each filtered as song (song.path)}
        <button type="button" onclick={() => select(song)} aria-pressed={current?.path === song.path} class="mb-1 block w-full rounded p-2 text-left hover:bg-yt-highlight {current?.path === song.path ? 'bg-yt-highlight' : ''}">
          <span class="block break-words text-xs font-medium">{song.title}</span>
          <span class="block truncate text-[10px] text-yt-text-secondary">{song.folder}</span>
        </button>
      {:else}
        <p class="p-2 text-xs text-yt-text-secondary">{loading ? "Buscando canciones…" : "No hay canciones en la carpeta de descargas."}</p>
      {/each}
    </div>
  </div>
  <audio bind:this={audio} bind:volume onplay={() => playing = true} onpause={() => playing = false} ontimeupdate={() => position = audio.currentTime} ondurationchange={() => duration = Number.isFinite(audio.duration) ? audio.duration : 0} onended={() => next(1)} onerror={() => { if (current) message = "No se pudo reproducir este formato o el archivo ya no está disponible." }}></audio>
</aside>

<style>
  .music-panel { width: 280px; min-height: 0; display: flex; flex-direction: column; }
  .music-panel.collapsed { width: 44px; }
  .album-space { background: linear-gradient(160deg, rgba(var(--album-color), .65), rgba(var(--album-color), .12)); transition: background 600ms ease; }
  @media (max-width: 1050px) {
    .music-panel { width: 240px; }
  }
</style>
