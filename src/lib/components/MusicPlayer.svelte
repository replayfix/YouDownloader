<script lang="ts">
  import { onMount } from "svelte"
  import { getCurrentWindow } from "@tauri-apps/api/window"
  import { floatingPlayerController } from "$lib/floating-player"
  import { musicActivity } from "$lib/music-activity"
  import { convertFileSrc, invoke, isTauri } from "@tauri-apps/api/core"
  import { requestedSong } from "$lib/music-playback"

  let { expanded = false, returnHref = "/tools/ytdlp" }: { expanded?: boolean; returnHref?: string } = $props()

  type Song = { path: string; title: string; folder: string; artist?: string; album?: string }
  let songs = $state<Song[]>([])
  let current = $state<Song | null>(null)
  let cover = $state<string | null>(null)
  let coverDialog: HTMLDialogElement
  let accent = $state("45, 85, 110")
  let query = $state("")
  let sortBy = $state<"title" | "artist" | "album">("title")
  let message = $state("")
  let loading = $state(false)
  let playing = $state(false)
  let position = $state(0)
  let duration = $state(0)
  let volume = $state(0.8)
  let shuffle = $state(false)
  let repeat = $state<"off" | "song" | "folder">("off")
  let resumePosition: number | null = null
  let restored = false
  const playbackKey = "youdownloader.playback.v1"
  let shuffleRemaining: string[] = []
  let playedPaths: string[] = []
  let compact = $state(false)
  let windowBusy = $state(false)
  let windowError = $state("")
  let floatingWindow: ReturnType<typeof floatingPlayerController> | undefined

  async function toggleCompact() {
    if (windowBusy) return
    windowBusy = true
    windowError = ""
    try {
      if (isTauri()) {
        floatingWindow ??= floatingPlayerController(getCurrentWindow())
        if (compact) await floatingWindow.restore()
        else await floatingWindow.enter()
      }
      compact = !compact
      document.documentElement.classList.toggle("floating-player", compact)
    } catch {
      windowError = "No se pudo cambiar el tamaño de la ventana. Inténtalo de nuevo."
    } finally { windowBusy = false }
  }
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
  const filtered = $derived(songs
    .filter(song => [song.title, song.artist, song.album, song.folder].join(" ").toLowerCase().includes(query.toLowerCase()) && (view !== "folders" || song.folder === selectedFolder))
    .sort((left, right) => (left[sortBy] || "").localeCompare(right[sortBy] || "", undefined, { sensitivity: "base", numeric: true }) || left.title.localeCompare(right.title)))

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

  async function select(song: Song, autoplay = true) {
    if (autoplay) resumePosition = null
    const request = ++generation
    current = song
    cover = null
    accent = "45, 85, 110"
    position = 0
    duration = 0
    message = ""
    audio.src = convertFileSrc(song.path)
    try {
      if (autoplay) {
        await prepareAudio()
        await audio.play()
      }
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

  let dancePhase = 0
  let danceEnergy = 0
  let danceLastTime = 0
  let dancePublishedAt = 0

  function animate() {
    const now = performance.now()
    const elapsed = Math.min((now - (danceLastTime || now)) / 1000, .05)
    danceLastTime = now
    if (analyser && frequencies) analyser.getByteFrequencyData(frequencies)
    const isPlaying = !!audio && !audio.paused && !audio.ended
    const bass = isPlaying && frequencies ? frequencies.slice(1, 12).reduce((total, value) => total + value, 0) / (11 * 255) : 0
    danceEnergy += (bass - danceEnergy) * .22
    if (isPlaying) dancePhase += elapsed * (5 + danceEnergy * 7)
    if (now - dancePublishedAt > 32) {
      musicActivity.set({ playing: isPlaying, energy: danceEnergy, phase: dancePhase })
      dancePublishedAt = now
    }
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
    const queue = repeat === "folder"
      ? songs.filter(song => song.folder === current?.folder)
      : view === "folders" ? songs.filter(song => song.folder === selectedFolder) : songs
    if (!queue.length) return
    let song: Song | undefined
    if (shuffle && direction < 0) {
      const previous = playedPaths.pop()
      song = queue.find(song => song.path === previous)
    } else if (shuffle) {
      shuffleRemaining = shuffleRemaining.filter(path => queue.some(song => song.path === path) && path !== current?.path)
      if (!shuffleRemaining.length) {
        shuffleRemaining = queue.filter(song => song.path !== current?.path).map(song => song.path)
      }
      const index = Math.floor(Math.random() * shuffleRemaining.length)
      const [path] = shuffleRemaining.splice(index, 1)
      song = queue.find(song => song.path === path)
      if (!song && repeat === "folder") song = current ?? undefined
    } else {
      const index = queue.findIndex(song => song.path === current?.path)
      const target = index + direction
      song = queue[target]
      if (!song && repeat === "folder") song = queue[(target + queue.length) % queue.length]
    }
    if (song) {
      if (direction > 0 && current) playedPaths.push(current.path)
      void select(song)
    }
  }

  function ended() {
    if (repeat === "song" && current) {
      audio.currentTime = 0
      void togglePlayback()
    } else next(1)
  }

  function cycleRepeat() {
    repeat = repeat === "off" ? "song" : repeat === "song" ? "folder" : "off"
    shuffleRemaining = []
    savePlayback()
  }

  function savePlayback() {
    if (!restored) return
    try {
      localStorage.setItem(playbackKey, JSON.stringify({
        path: current?.path ?? null,
        position: resumePosition ?? (Number.isFinite(audio?.currentTime) ? audio.currentTime : 0),
        volume, shuffle, repeat, view, selectedFolder, sortBy,
      }))
    } catch { /* Playback remains available when storage is full or unavailable. */ }
  }

  async function restorePlayback() {
    try {
      const saved = JSON.parse(localStorage.getItem(playbackKey) ?? "null")
      if (saved && typeof saved === "object") {
        if (typeof saved.volume === "number" && Number.isFinite(saved.volume)) volume = Math.max(0, Math.min(1, saved.volume))
        shuffle = saved.shuffle === true
        if (["off", "song", "folder"].includes(saved.repeat)) repeat = saved.repeat
        if (saved.view === "folders") view = "folders"
        if (["title", "artist", "album"].includes(saved.sortBy)) sortBy = saved.sortBy
        if (typeof saved.selectedFolder === "string") selectedFolder = saved.selectedFolder
        await refresh()
        const song = songs.find(song => song.path === saved.path)
        if (song && !current) {
          resumePosition = typeof saved.position === "number" && Number.isFinite(saved.position) ? Math.max(0, saved.position) : 0
          await select(song, false)
        }
      }
    } catch { /* Ignore an invalid or obsolete saved session. */ }
    restored = true
  }

  function metadataLoaded() {
    if (resumePosition !== null) {
      audio.currentTime = Math.min(resumePosition, Math.max(0, audio.duration - 0.1))
      position = audio.currentTime
      resumePosition = null
    }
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
    void restorePlayback()
    void refresh()
    const saveInterval = setInterval(savePlayback, 1000)
    window.addEventListener("pagehide", savePlayback)
    const interval = setInterval(refresh, 20000)
    window.addEventListener("focus", refresh)
    return () => {
      savePlayback()
      document.documentElement.classList.remove("floating-player")
      if (compact) void floatingWindow?.restore().catch(console.error)
      clearInterval(saveInterval)
      window.removeEventListener("pagehide", savePlayback)
      musicActivity.set({ playing: false, energy: 0, phase: 0 })
      cancelAnimationFrame(animationFrame)
      void audioContext?.close()
      clearInterval(interval)
      window.removeEventListener("pointerdown", dismissFolders)
      window.removeEventListener("focus", refresh)
    }
  })
</script>

<svelte:window onkeydown={event => { if (event.key === "Escape") folderMenuOpen = false }} />
<aside aria-label="Reproductor de música" ondragover={event => { if (event.dataTransfer?.types.includes("application/x-youdownloader-music")) event.preventDefault() }} ondrop={event => { event.preventDefault(); const path = event.dataTransfer?.getData("application/x-youdownloader-music"); if (path) void playPath(path) }} class="music-panel shrink-0 border-l border-yt-border bg-yt-surface text-yt-text" class:expanded class:compact={compact && expanded} class:hidden={!expanded} class:collapsed={collapsed && !expanded} style={`--album-color: ${accent}`}>
  {#if !compact}
  <div data-tauri-drag-region class="player-heading flex items-center gap-3 border-b border-yt-border p-3">
    {#if expanded && !compact}
      <a href={returnHref} class="flex items-center gap-2 rounded-lg px-3 py-2 text-sm hover:bg-yt-highlight">
        <span class="material-symbols-outlined">arrow_back</span>
        Regresar a YouDownloader
      </a>
    {/if}
    {#if (!collapsed || expanded) && !compact}<h2 class="text-sm font-semibold">{expanded ? "Reproductor · Mi música" : "Mi música"}</h2>{/if}
    {#if expanded}
      <button type="button" class="compact-toggle ml-auto flex items-center gap-2 rounded-lg px-3 py-2 text-sm hover:bg-yt-highlight" title={compact ? "Restaurar tamaño anterior" : "Abrir reproductor flotante"} aria-pressed={compact} disabled={windowBusy} onclick={toggleCompact}>
        <span class="material-symbols-outlined">{compact ? "open_in_full" : "close_fullscreen"}</span>
        {compact ? "Ampliar reproductor" : "Minimizar reproductor"}
      </button>
    {/if}
    {#if !expanded}
    <button type="button" onclick={() => collapsed = !collapsed} aria-label={collapsed ? "Abrir reproductor" : "Ocultar reproductor"} class="rounded p-1 hover:bg-yt-highlight">
      <span class="material-symbols-outlined">{collapsed ? "music_note" : "chevron_right"}</span>
    </button>
    {/if}
  </div>
  {/if}
  {#if windowError}<p role="alert" class="px-3 py-2 text-sm text-yt-error">{windowError}</p>{/if}
  <div class:hidden={collapsed && !expanded} class="player-content flex min-h-0 flex-1 flex-col">
    <div class="album-space space-y-3 p-4">
      {#if compact}
        <div class="floating-tools" data-tauri-drag-region title="Arrastrar para mover el reproductor">
          <span class="material-symbols-outlined" data-tauri-drag-region>drag_indicator</span>
          <button type="button" disabled={windowBusy} onclick={toggleCompact} aria-label="Regresar al reproductor completo" title="Regresar al reproductor completo"><span class="material-symbols-outlined">open_in_full</span></button>
        </div>
      {/if}
      <canvas bind:this={waveform} aria-hidden="true" class="waveform"></canvas>
      <div class="now-playing">
      {#if cover}
        <button type="button" class="cover-button" aria-label="Ampliar portada de la canción" onclick={() => coverDialog.showModal()}>
          <img src={cover} alt="Portada del álbum" onload={colorFromCover} class="aspect-square w-36 rounded-xl object-cover shadow-lg" />
        </button>
      {:else}
        <div class="flex aspect-square w-36 items-center justify-center rounded-xl bg-black/15">
          <span class="material-symbols-outlined text-5xl">album</span>
        </div>
      {/if}
      <div class="track-info">
        <p class="track-title" title={current?.title}>{current?.title ?? "Elige una canción"}</p>
        {#if current}<p class="track-folder">{[current.artist, current.album].filter(Boolean).join(" · ") || folderLabel(current.folder)}</p>{/if}
      </div>
      </div>
      <div class="transport">
      <div class="flex items-center justify-center gap-3">
        <button type="button" aria-label="Reproducción aleatoria" aria-pressed={shuffle} title="Reproducción aleatoria" onclick={() => { shuffle = !shuffle; shuffleRemaining = []; playedPaths = []; savePlayback() }} class:active-control={shuffle}><span class="material-symbols-outlined">shuffle</span></button>
        <button type="button" aria-label="Canción anterior" onclick={() => next(-1)} disabled={!current} class="disabled:opacity-40"><span class="material-symbols-outlined">skip_previous</span></button>
        <button type="button" aria-label={playing ? "Pausar" : "Reproducir"} onclick={togglePlayback} disabled={!current} class="play-button disabled:opacity-40"><span class="material-symbols-outlined">{playing ? "pause" : "play_arrow"}</span></button>
        <button type="button" aria-label="Canción siguiente" onclick={() => next(1)} disabled={!current} class="disabled:opacity-40"><span class="material-symbols-outlined">skip_next</span></button>
        <button type="button" aria-label={repeat === "song" ? "Repetir canción" : repeat === "folder" ? "Repetir carpeta" : "Repetición desactivada"} title={repeat === "song" ? "Repetir canción" : repeat === "folder" ? "Repetir carpeta" : "Repetición desactivada"} aria-pressed={repeat !== "off"} onclick={cycleRepeat} class:active-control={repeat !== "off"}><span class="material-symbols-outlined">{repeat === "song" ? "repeat_one" : repeat === "folder" ? "folder" : "repeat"}</span></button>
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
    <div class="flex items-center gap-2 px-3 pb-3 text-sm">
      <span>Ordenar por</span>
      <select aria-label="Ordenar biblioteca por" bind:value={sortBy} class="appearance-none rounded border border-yt-border bg-yt-bg py-1 pl-3 pr-9" style="background-image: url(&quot;data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='16' height='16' viewBox='0 0 24 24' fill='none' stroke='%239ca3af' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='m6 9 6 6 6-6'/%3E%3C/svg%3E&quot;); background-repeat: no-repeat; background-position: right 10px center;">
        <option value="title">Título</option>
        <option value="artist">Artista</option>
        <option value="album">Álbum</option>
      </select>
    </div>
    <p role="status" class="px-3 text-xs text-yt-text-secondary">{message}</p>
    <div class="min-h-0 flex-1 overflow-y-auto p-2">
      {#each filtered as song (song.path)}
        <button type="button" onclick={() => select(song)} aria-pressed={current?.path === song.path} class="mb-1 block w-full rounded p-2 text-left hover:bg-yt-highlight {current?.path === song.path ? 'bg-yt-highlight' : ''}">
          <span class="block break-words text-xs font-medium">{song.title}</span>
          <span class="block truncate text-xs text-yt-text-secondary">{song.artist || "Artista desconocido"} · {song.album || "Álbum desconocido"}</span>
          <span class="block truncate text-[10px] text-yt-text-secondary">{folderLabel(song.folder)}</span>
        </button>
      {:else}
        <p class="p-2 text-xs text-yt-text-secondary">{loading ? "Buscando canciones…" : "No hay canciones en la carpeta de descargas."}</p>
      {/each}
    </div>
    </div>
  </div>
  <audio crossorigin="anonymous" preload="metadata" bind:this={audio} bind:volume onloadedmetadata={metadataLoaded} onplay={() => playing = true} onpause={() => { playing = false; savePlayback() }} ontimeupdate={() => position = audio.currentTime} ondurationchange={() => duration = Number.isFinite(audio.duration) ? audio.duration : 0} onended={ended} onerror={() => { if (current) message = "No se pudo reproducir este formato o el archivo ya no está disponible." }}></audio>
</aside>

<dialog bind:this={coverDialog} class="cover-dialog" aria-label="Portada de la canción en reproducción" onclick={event => { if (event.target === coverDialog) coverDialog.close() }} onkeydown={event => { if (event.key === "Escape") coverDialog.close() }}>
  <div class="cover-preview">
    {#if cover}<img src={cover} alt={current?.album ? "Portada de " + current.album : "Portada de la canción"} />{/if}
    <h2>{current?.title ?? "Sin canción"}</h2>
    <p>{[current?.artist, current?.album].filter(Boolean).join(" · ")}</p>
    <form method="dialog"><button type="submit">Cerrar</button></form>
  </div>
</dialog>

<style>
  .cover-button { display: block; flex-shrink: 0; border-radius: 12px; cursor: zoom-in; }
  .cover-button:focus-visible { outline: 2px solid var(--color-yt-primary); outline-offset: 4px; }
  .cover-dialog { position: fixed; inset: 0; margin: auto; width: min(640px, 94vw); max-height: 94dvh; padding: 20px; border: 0; background: transparent; color: white; overflow-y: auto; }
  .cover-dialog::backdrop { background: rgba(0, 0, 0, .3); backdrop-filter: blur(3px); }
  .cover-preview { text-align: center; text-shadow: 0 2px 10px #000; }
  .cover-preview > img { display: block; width: auto; max-width: 100%; height: auto; max-height: 66dvh; margin: 0 auto; object-fit: contain; border-radius: 10px;
    -webkit-mask-image: linear-gradient(to right, transparent, black 8%, black 92%, transparent), linear-gradient(to bottom, transparent, black 8%, black 92%, transparent);
    mask-image: linear-gradient(to right, transparent, black 8%, black 92%, transparent), linear-gradient(to bottom, transparent, black 8%, black 92%, transparent);
    -webkit-mask-composite: source-in; mask-composite: intersect; }
  .cover-preview h2 { margin-top: 16px; font-size: 20px; font-weight: 600; overflow-wrap: anywhere; }
  .cover-preview p { margin-top: 6px; color: #d1d5db; overflow-wrap: anywhere; }
  .cover-preview button { margin-top: 18px; padding: 8px 24px; border-radius: 24px; background: #ffffff18; font-weight: 600; }
  .cover-preview button:hover { background: #ffffff30; }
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
  .expanded .now-playing .cover-button, .expanded .now-playing img, .expanded .now-playing > div:first-child { width: 64px; height: 64px; margin: 0; flex-shrink: 0; border-radius: 6px; }
  .music-panel.compact { background: transparent; border: 0; }
  .floating-tools { position: absolute; top: 4px; left: 12px; right: 12px; display: flex; align-items: center; justify-content: space-between; height: 30px; cursor: grab; }
  .floating-tools > span { opacity: .5; }
  .floating-tools button { display: grid; place-items: center; padding: 4px; border-radius: 50%; cursor: pointer; }
  .floating-tools button:hover { background: var(--color-yt-highlight); }
  .compact .player-heading { min-height: 44px; padding: 4px 12px; flex-shrink: 0; }
  .compact .compact-toggle { font-size: 12px; gap: 8px; }
  .compact .player-content { justify-content: center; align-items: stretch; overflow-y: auto; padding: 0; }
  .compact .library { display: none; }
  .compact .album-space { order: 0; display: flex; flex-direction: column; width: 100%; min-height: 0; flex: 1; justify-content: space-between; gap: 8px; padding: 30px 16px 12px; background: linear-gradient(160deg, rgba(var(--album-color), .3), rgba(var(--album-color), .08)), var(--color-yt-surface); border: 1px solid rgba(var(--album-color), .65); border-radius: 20px; overflow: hidden; box-shadow: 0 20px 60px #0005; }
  .compact .now-playing { width: 100%; gap: 12px; }
  .compact .now-playing .cover-button, .compact .now-playing img, .compact .now-playing > div:first-child { width: 42px; height: 42px; }
  .compact .timeline { display: grid; grid-template-columns: 2.5rem minmax(0, 1fr) 2.5rem; width: 100%; gap: 10px; order: 1; }
  .compact .transport { order: 2; padding: 0; }
  .compact .play-button { width: 44px; height: 44px; background: rgba(var(--album-color), .2); }
  .compact .play-button span { font-size: 28px; }
  .compact .transport > div { gap: 16px; }
  .compact .volume { order: 3; width: 100%; font-size: 11px; }
  .compact .track-title { font-size: 16px; }
  .compact .track-folder { font-size: 12px; }
  .compact .waveform { opacity: .8; }
  @media (max-width: 800px) { .compact-toggle:not([aria-pressed="true"]) { font-size: 0; gap: 0; } .compact-toggle span { font-size: 24px; } }
  .track-info { min-width: 0; }
  .track-title { font-size: 15px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .track-folder { margin-top: 4px; font-size: 11px; opacity: .7; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .volume { justify-self: end; width: min(100%, 190px); }
  input[type="range"] { height: 4px; accent-color: rgb(var(--album-color)); cursor: pointer; }
  .play-button { display: grid; place-items: center; width: 52px; height: 52px; border-radius: 50%; border: 3px solid rgb(var(--album-color)); background: var(--color-yt-bg, #222); color: var(--color-yt-text, white); }
  .play-button span { font-size: 30px; }
  .active-control { color: var(--color-yt-primary); }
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
