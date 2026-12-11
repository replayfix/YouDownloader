<script lang="ts">
  import { musicActivity } from "$lib/music-activity"
  let routine = $state(0)
  let remainingRoutines: number[] = []
  function nextRoutine() {
    if (!remainingRoutines.length) {
      remainingRoutines = [0, 1, 2, 3].filter(value => value !== routine)
      for (let i = remainingRoutines.length - 1; i > 0; i--) {
        const j = Math.floor(Math.random() * (i + 1))
        ;[remainingRoutines[i], remainingRoutines[j]] = [remainingRoutines[j], remainingRoutines[i]]
      }
    }
    routine = remainingRoutines.pop() ?? 0
  }
</script>

<div class="mascot-slot" aria-hidden="true">
  <div class="mascot" class:dancing={$musicActivity.playing} class:flare={routine % 2 === 1} class:mirrored={routine >= 2}>
    <img src="/images/dancing-mascot.png" alt="" class="rest-pose" />
    <div class="dance-frames" onanimationiteration={nextRoutine}></div>
  </div>
</div>

<style>
  .mascot-slot { display: flex; justify-content: center; align-items: center; height: 106px; flex-shrink: 1; min-height: 0; overflow: hidden; pointer-events: none; }
  .mascot { position: relative; width: 96px; height: 96px; }
  .rest-pose { display: block; width: 100%; height: 100%; object-fit: contain; }
  .dance-frames { display: none; position: absolute; inset: 0; background-image: url('/images/mascot-hiphop-sheet.png'); background-size: 400% 300%; background-repeat: no-repeat; }
  .dancing .rest-pose { visibility: hidden; }
  .dancing .dance-frames { display: block; animation: hip-hop 2.4s steps(1, end) infinite; }
  .mirrored .dance-frames { transform: scaleX(-1); }
  .flare .dance-frames { background-image: url("/images/mascot-flare-sheet.png"); }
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
