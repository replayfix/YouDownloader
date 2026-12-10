<script lang="ts">
  import { onMount } from "svelte"
  import { convertFileSrc, invoke, isTauri } from "@tauri-apps/api/core"
  import { requestedSong } from "$lib/music-playback"

  let { expanded = false, returnHref = "/tools/ytdlp" }: { expanded?: boolean; returnHref?: string } = $props()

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
  let view = $state("songs")
  let selectedFolder = $state("")
  let folderMenuOpen = $state(false)
  let folderMenu = $state<HTMLDivElement>()
  let audio: HTMLAudioElement
  let waveform: HTMLCanvasElement
  let audioContext: AudioContext | undefined
  let analyser: AnalyserNode | undefined
  let frequencies: Uint8Array<ArrayBuffer> | undefined
  let animationFrame = 0
  let wavePhase = 0
  const waveLevels = new Float32Array(48)
  let generation = 0
  const folders = $derived([...new Set(songs.map(song => song.folder))].sort())
  const filtered = $derived(songs.filter(song => (song.title + song.folder).toLowerCase().includes(query.toLowerCase()) && (view !== "folders" || song.folder === selectedFolder)))

  function folderLabel(folder: string) {
    return folder.replace(/ \[(?:[a-zA-Z0-9]{22}|\d{1,20})\](?=$|[\\/])/g, "") || "Descargas"
  }

  $effect(() => {
    const path = $requestedSong
    if (path && audio) {
      requestedSong.set(null)
      void playPath(path)
    }
  })

  async function playPath(path: string) {
    await refresh()
    const song = songs.find(song => song.path === path)
    if (song) {
      collapsed = false
      await select(song)
    } else message = "La canción no se encuentra en la biblioteca de descargas."
  }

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
      await prepareAudio()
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
      try { await prepareAudio(); await audio.play() } catch { message = "No se pudo reproducir este archivo." }
    } else audio.pause()
  }

  async function prepareAudio() {
    if (!audioContext) {
      try {
        audioContext = new AudioContext()
        const source = audioContext.createMediaElementSource(audio)
        analyser = audioContext.createAnalyser()
        analyser.fftSize = 256
        analyser.smoothingTimeConstant = 0.85
        frequencies = new Uint8Array(analyser.frequencyBinCount)
        source.connect(analyser)
        analyser.connect(audioContext.destination)
      } catch {
        // Playback still works when the webview has no Web Audio support.
        analyser = undefined
      }
    }
    if (audioContext?.state === "suspended") await audioContext.resume()
  }

  function animate() {
    if (audio && !audio.paused && !audio.seeking) position = audio.currentTime
    const context = waveform?.getContext("2d")
    if (context && expanded) {
      const width = waveform.clientWidth
      const height = waveform.clientHeight
      const ratio = window.devicePixelRatio || 1
      if (waveform.width !== Math.round(width * ratio) || waveform.height !== Math.round(height * ratio)) {
        waveform.width = Math.round(width * ratio)
        waveform.height = Math.round(height * ratio)
      }
      context.setTransform(ratio, 0, 0, ratio, 0, 0)
      context.clearRect(0, 0, width, height)
      if (analyser && frequencies) analyser.getByteFrequencyData(frequencies)
      wavePhase += 0.025
      for (let i = 0; i < waveLevels.length; i++) {
        const amplitude = playing && frequencies ? frequencies[i + 1] / 255 : 0
        waveLevels[i] += (amplitude - waveLevels[i]) * 0.15
      }
      for (let layer = 0; layer < 3; layer++) {
        context.beginPath()
        context.moveTo(0, height)
        for (let x = 0; x <= width; x += 4) {
          const sample = (x / Math.max(width, 1)) * (waveLevels.length - 1)
          const index = Math.floor(sample)
          const level = waveLevels[index] + (waveLevels[Math.min(index + 1, waveLevels.length - 1)] - waveLevels[index]) * (sample - index)
          const envelope = Math.sin((x / Math.max(width, 1)) * Math.PI)
          const motion = 0.65 + 0.35 * Math.sin(sample * 0.5 + wavePhase + layer * 1.8)
          context.lineTo(x, height - level * envelope * motion * height * (0.9 - layer * 0.18))
        }
        context.lineTo(width, height)
        context.closePath()
        context.fillStyle = `rgba(${accent}, ${0.16 + layer * 0.08})`
        context.fill()
      }
    }
    animationFrame = requestAnimationFrame(animate)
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
    animationFrame = requestAnimationFrame(animate)
    const dismissFolders = (event: PointerEvent) => {
      if (folderMenu && !folderMenu.contains(event.target as Node)) folderMenuOpen = false
    }
    window.addEventListener("pointerdown", dismissFolders)
    collapsed = window.innerWidth < 900
    void refresh()
    const interval = setInterval(refresh, 20000)
    window.addEventListener("focus", refresh)
    return () => {
      cancelAnimationFrame(animationFrame)
      void audioContext?.close()
      clearInterval(interval)
      window.removeEventListener("pointerdown", dismissFolders)
      window.removeEventListener("focus", refresh)
    }
  })
</script>

<svelte:window onkeydown={event => { if (event.key === "Escape") folderMenuOpen = false }} />
<aside aria-label="Reproductor de música" ondragover={event => { if (event.dataTransfer?.types.includes("application/x-youdownloader-music")) event.preventDefault() }} ondrop={event => { event.preventDefault(); const path = event.dataTransfer?.getData("application/x-youdownloader-music"); if (path) void playPath(path) }} class="music-panel shrink-0 border-l border-yt-border bg-yt-surface text-yt-text" class:expanded class:hidden={!expanded} class:collapsed={collapsed && !expanded} style={`--album-color: ${accent}`}>
  <div data-tauri-drag-region class="flex items-center gap-3 border-b border-yt-border p-3">
    {#if expanded}
      <a href={returnHref} class="flex items-center gap-2 rounded-lg px-3 py-2 text-sm hover:bg-yt-highlight">
        <span class="material-symbols-outlined">arrow_back</span>
        Regresar a YouDownloader
      </a>
    {/if}
    {#if !collapsed || expanded}<h2 class="text-sm font-semibold">{expanded ? "Reproductor · Mi música" : "Mi música"}</h2>{/if}
    {#if !expanded}
    <button type="button" onclick={() => collapsed = !collapsed} aria-label={collapsed ? "Abrir reproductor" : "Ocultar reproductor"} class="rounded p-1 hover:bg-yt-highlight">
      <span class="material-symbols-outlined">{collapsed ? "music_note" : "chevron_right"}</span>
    </button>
    {/if}
  </div>
  <div class:hidden={collapsed && !expanded} class="player-content flex min-h-0 flex-1 flex-col">
    <div class="album-space space-y-3 p-4">
      <canvas bind:this={waveform} aria-hidden="true" class="waveform"></canvas>
      <div class="now-playing">
      {#if cover}
        <img src={cover} alt="Portada del álbum" onload={colorFromCover} class="aspect-square w-36 rounded-xl object-cover shadow-lg" />
      {:else}
        <div class="flex aspect-square w-36 items-center justify-center rounded-xl bg-black/15">
          <span class="material-symbols-outlined text-5xl">album</span>
        </div>
      {/if}
      <div class="track-info">
        <p class="track-title" title={current?.title}>{current?.title ?? "Elige una canción"}</p>
        {#if current}<p class="track-folder">{folderLabel(current.folder)}</p>{/if}
      </div>
      </div>
      <div class="transport">
      <div class="flex items-center justify-center gap-3">
        <button type="button" aria-label="Canción anterior" onclick={() => next(-1)} disabled={!current} class="disabled:opacity-40"><span class="material-symbols-outlined">skip_previous</span></button>
        <button type="button" aria-label={playing ? "Pausar" : "Reproducir"} onclick={togglePlayback} disabled={!current} class="play-button disabled:opacity-40"><span class="material-symbols-outlined">{playing ? "pause" : "play_arrow"}</span></button>
        <button type="button" aria-label="Canción siguiente" onclick={() => next(1)} disabled={!current} class="disabled:opacity-40"><span class="material-symbols-outlined">skip_next</span></button>
      </div>
      </div>
      <div class="timeline">
      <span>{time(position)}</span>
      <input aria-label="Posición de reproducción" type="range" min="0" max={duration || 0} step="any" value={position} disabled={!duration} oninput={event => { position = Number(event.currentTarget.value); audio.currentTime = position }} class="w-full" />
      <span>{time(duration)}</span>
      </div>
      <label class="volume flex items-center gap-2 text-xs">Volumen <input type="range" min="0" max="1" step="0.01" bind:value={volume} aria-label="Volumen" class="min-w-0 flex-1" /></label>
    </div>
    <div class="library flex min-h-0 flex-1 flex-col">
    {#if expanded}
      <div class="flex flex-wrap items-center gap-2 p-3">
        <h1 class="mr-4 text-3xl font-semibold">Música</h1>
        <button type="button" aria-pressed={view === "songs"} onclick={() => { view = "songs"; folderMenuOpen = false }} class="rounded border border-yt-border px-3 py-2">Canciones</button>
        <div class="folder-picker" bind:this={folderMenu} role="group" aria-label="Carpetas de música">
          <button type="button" aria-expanded={folderMenuOpen} aria-controls="music-folders" onclick={() => folderMenuOpen = !folderMenuOpen} class="flex items-center gap-2 rounded border border-yt-border px-3 py-2">
            Carpetas <span class="material-symbols-outlined">expand_more</span>
          </button>
          {#if folderMenuOpen}
            <div id="music-folders" class="folder-menu">
              {#each folders as folder}
                <button type="button" aria-pressed={view === "folders" && selectedFolder === folder} onclick={() => { selectedFolder = folder; view = "folders"; folderMenuOpen = false }} class="folder-option">
                  <span class="material-symbols-outlined">folder</span>
                  <span>{folderLabel(folder)}</span>
                  <span class="text-xs">{songs.filter(song => song.folder === folder).length}</span>
                </button>
              {:else}
                <p class="p-3 text-sm">No hay carpetas con música.</p>
              {/each}
            </div>
          {/if}
        </div>
        {#if view === "folders"}<span class="text-sm text-yt-text-secondary">{folderLabel(selectedFolder)}</span>{/if}
      </div>
    {/if}
    <div class="flex gap-2 p-3">
      <input aria-label="Buscar música descargada" placeholder="Buscar en mi música" bind:value={query} class="min-w-0 flex-1 rounded border border-yt-border bg-yt-bg px-2 py-1 text-sm" />
      <button type="button" onclick={refresh} disabled={loading} aria-label="Actualizar biblioteca"><span class="material-symbols-outlined">refresh</span></button>
    </div>
    <p role="status" class="px-3 text-xs text-yt-text-secondary">{message}</p>
    <div class="min-h-0 flex-1 overflow-y-auto p-2">
      {#each filtered as song (song.path)}
        <button type="button" onclick={() => select(song)} aria-pressed={current?.path === song.path} class="mb-1 block w-full rounded p-2 text-left hover:bg-yt-highlight {current?.path === song.path ? 'bg-yt-highlight' : ''}">
          <span class="block break-words text-xs font-medium">{song.title}</span>
          <span class="block truncate text-[10px] text-yt-text-secondary">{folderLabel(song.folder)}</span>
        </button>
      {:else}
        <p class="p-2 text-xs text-yt-text-secondary">{loading ? "Buscando canciones…" : "No hay canciones en la carpeta de descargas."}</p>
      {/each}
    </div>
    </div>
  </div>
  <audio crossorigin="anonymous" bind:this={audio} bind:volume onplay={() => playing = true} onpause={() => playing = false} ontimeupdate={() => position = audio.currentTime} ondurationchange={() => duration = Number.isFinite(audio.duration) ? audio.duration : 0} onended={() => next(1)} onerror={() => { if (current) message = "No se pudo reproducir este formato o el archivo ya no está disponible." }}></audio>
</aside>

<style>
  .music-panel { width: 280px; min-height: 0; display: flex; flex-direction: column; }
  .music-panel.collapsed { width: 44px; }
  .music-panel.hidden { display: none; }
  .music-panel.expanded { width: auto; flex: 1; min-width: 0; border: 0; }
  .expanded .player-content { display: flex; flex-direction: column; }
  .expanded .library { order: 0; padding: 1rem 2rem; }
  .expanded .album-space { order: 1; display: grid; grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr); gap: 1rem 1.5rem; align-items: center; margin: 0; flex-shrink: 0; border-top: 1px solid var(--color-yt-border); }
  .expanded .album-space > * { margin: 0; }
  .expanded .timeline { grid-column: 1 / -1; grid-row: 1; display: grid; grid-template-columns: 3rem minmax(0, 1fr) 3rem; align-items: center; gap: .8rem; font-size: 11px; font-variant-numeric: tabular-nums; }
  .expanded .now-playing { display: flex; align-items: center; gap: 1rem; min-width: 0; }
  .expanded .now-playing img, .expanded .now-playing > div:first-child { width: 64px; height: 64px; margin: 0; flex-shrink: 0; border-radius: 6px; }
  .track-info { min-width: 0; }
  .track-title { font-size: 15px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .track-folder { margin-top: 4px; font-size: 11px; opacity: .7; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .volume { justify-self: end; width: min(100%, 190px); }
  input[type="range"] { height: 4px; accent-color: rgb(var(--album-color)); cursor: pointer; }
  .play-button { display: grid; place-items: center; width: 52px; height: 52px; border-radius: 50%; border: 3px solid rgb(var(--album-color)); background: var(--color-yt-bg, #222); color: var(--color-yt-text, white); }
  .play-button span { font-size: 30px; }
  .folder-picker { position: relative; }
  .folder-menu { position: absolute; top: calc(100% + 8px); left: 0; width: min(340px, 65vw); max-height: 320px; overflow-y: auto; z-index: 30; padding: 8px; border: 1px solid var(--color-yt-border); border-radius: 18px; background: var(--color-yt-surface); box-shadow: 0 16px 40px #0004; }
  .folder-option { display: flex; align-items: center; gap: 10px; width: 100%; margin-bottom: 4px; padding: 12px; border-radius: 12px; text-align: left; background: var(--color-yt-bg); }
  .folder-option:hover, .folder-option[aria-pressed="true"] { background: var(--color-yt-highlight); }
  .folder-option > span:nth-child(2) { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  @media (max-width: 700px) {
    .expanded .library { padding: .5rem; }
    .expanded .album-space { grid-template-columns: minmax(0, 1fr) auto; }
    .expanded .volume { grid-column: 1 / -1; }
  }
  .album-space { position: relative; isolation: isolate; background: linear-gradient(160deg, rgba(var(--album-color), .3), rgba(var(--album-color), .08)); transition: background 600ms ease; }
  .waveform { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; z-index: -1; }
  @media (max-width: 1050px) {
    .music-panel { width: 240px; }
  }
</style>
