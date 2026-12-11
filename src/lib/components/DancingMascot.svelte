<script lang="ts">
  import { musicActivity } from "$lib/music-activity"
</script>
<div class="mascot-slot" aria-hidden="true">
  <img src="/images/dancing-mascot.png" alt="" class="mascot" style:transform={$musicActivity.playing ? `translateY(${-Math.abs(Math.sin($musicActivity.phase * 2)) * (2 + $musicActivity.energy * 7)}px) rotate(${Math.sin($musicActivity.phase) * (2 + $musicActivity.energy * 7)}deg) scale(${1 + $musicActivity.energy * .035})` : "none"} />
</div>
<style>
  .mascot-slot { display: flex; justify-content: center; align-items: center; height: 106px; flex-shrink: 1; min-height: 0; overflow: hidden; pointer-events: none; }
  .mascot { width: 78px; height: 90px; object-fit: contain; transform-origin: 50% 88%; will-change: transform; }
  @media (max-height: 650px) { .mascot-slot { height: 66px; } .mascot { width: 48px; height: 58px; } }
  @media (prefers-reduced-motion: reduce) { .mascot { transform: none !important; } }
</style>
