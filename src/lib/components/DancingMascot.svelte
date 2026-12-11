<script lang="ts">
  import { onMount } from "svelte"
  import { musicActivity } from "$lib/music-activity"
  let ready = $state(false)
  let routine = $state(2)
  onMount(() => {
    let disposed = false
    const assets = ["/images/mascot-hiphop-smooth-sheet.png", "/images/mascot-hiphop-sheet.png", "/images/mascot-flare-sheet.png"]
    void Promise.all(assets.map(async src => {
      const image = new Image()
      image.src = src
      await image.decode()
    })).then(() => { if (!disposed) ready = true }).catch(() => { /* Keep the rest pose if an asset cannot load. */ })
    return () => { disposed = true }
  })
  let remainingRoutines: number[] = []
  function nextRoutine() {
    if (!remainingRoutines.length) {
      remainingRoutines = [0, 1, 2, 3, 4, 5].filter(value => value !== routine)
      for (let i = remainingRoutines.length - 1; i > 0; i--) {
        const j = Math.floor(Math.random() * (i + 1))
        ;[remainingRoutines[i], remainingRoutines[j]] = [remainingRoutines[j], remainingRoutines[i]]
      }
    }
    routine = remainingRoutines.pop() ?? 0
  }
</script>

<div class="mascot-slot" aria-hidden="true">
  <div class="mascot" class:dancing={$musicActivity.playing && ready} class:flare={routine % 3 === 1} class:original={routine % 3 === 2} class:mirrored={routine >= 3}>
    <img src="/images/dancing-mascot.png" alt="" class="rest-pose" />
    <div class="dance-frames" onanimationiteration={nextRoutine}></div>
  </div>
</div>

<style>
  .mascot-slot { display: flex; justify-content: center; align-items: center; height: 106px; flex-shrink: 1; min-height: 0; overflow: hidden; pointer-events: none; }
  .mascot { position: relative; width: 96px; height: 96px; }
  .rest-pose { display: block; width: 100%; height: 100%; object-fit: contain; }
  .dance-frames { display: block; visibility: hidden; position: absolute; inset: 0; background-image: url('/images/mascot-hiphop-smooth-sheet.png'); background-size: 600% 400%; background-repeat: no-repeat; animation: smooth-hop 2.4s steps(1, end) infinite; animation-play-state: paused; }
  .dancing .rest-pose { visibility: hidden; }
  .dancing .dance-frames { visibility: visible; animation-play-state: running; }
  .mirrored .dance-frames { transform: scaleX(-1); }
  .original .dance-frames { background-image: url("/images/mascot-hiphop-sheet.png"); background-size: 400% 300%; animation-name: hip-hop; }
  .flare .dance-frames { background-image: url("/images/mascot-flare-sheet.png"); background-size: 400% 300%; animation-name: hip-hop; }
  @keyframes smooth-hop {
    0.00000% { background-position: 0% 0%; }
    4.16667% { background-position: 20% 0%; }
    8.33333% { background-position: 40% 0%; }
    12.50000% { background-position: 60% 0%; }
    16.66667% { background-position: 80% 0%; }
    20.83333% { background-position: 100% 0%; }
    25.00000% { background-position: 0% 33.33333333333333%; }
    29.16667% { background-position: 20% 33.33333333333333%; }
    33.33333% { background-position: 40% 33.33333333333333%; }
    37.50000% { background-position: 60% 33.33333333333333%; }
    41.66667% { background-position: 80% 33.33333333333333%; }
    45.83333% { background-position: 100% 33.33333333333333%; }
    50.00000% { background-position: 0% 66.66666666666666%; }
    54.16667% { background-position: 20% 66.66666666666666%; }
    58.33333% { background-position: 40% 66.66666666666666%; }
    62.50000% { background-position: 60% 66.66666666666666%; }
    66.66667% { background-position: 80% 66.66666666666666%; }
    70.83333% { background-position: 100% 66.66666666666666%; }
    75.00000% { background-position: 0% 100%; }
    79.16667% { background-position: 20% 100%; }
    83.33333% { background-position: 40% 100%; }
    87.50000% { background-position: 60% 100%; }
    91.66667% { background-position: 80% 100%; }
    95.83333% { background-position: 100% 100%; }
    100% { background-position: 0% 0%; }
  }
  @keyframes hip-hop {
    0% { background-position: 0% 0%; }
    8.333% { background-position: 33.333333% 0%; }
    16.667% { background-position: 66.666667% 0%; }
    25% { background-position: 100% 0%; }
    33.333% { background-position: 0% 50%; }
    41.667% { background-position: 33.333333% 50%; }
    50% { background-position: 66.666667% 50%; }
    58.333% { background-position: 100% 50%; }
    66.667% { background-position: 0% 100%; }
    75% { background-position: 33.333333% 100%; }
    83.333% { background-position: 66.666667% 100%; }
    91.667% { background-position: 100% 100%; }
    100% { background-position: 0% 0%; }
  }
  @media (max-height: 650px) { .mascot-slot { height: 66px; } .mascot { width: 60px; height: 60px; } }
  @media (prefers-reduced-motion: reduce) { .dancing .rest-pose { visibility: visible; } .dancing .dance-frames { display: none; animation: none; } }
</style>
