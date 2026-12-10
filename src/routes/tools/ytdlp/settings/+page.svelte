<script lang="ts">
  import { commands } from "$lib/bindings"
  import type { AppSettings } from "$lib/bindings"
  import { defaultAdvancedOptions } from "$lib/advanced"
  import { countActiveAdvancedOptions } from "$lib/ytdlp/download-page"
  import AdvancedOptionsDrawer from "$lib/components/AdvancedOptionsDrawer.svelte"
  import { onMount } from "svelte"
  import { t, setLocale, getLocale, supportedLocales } from "$lib/i18n/index.svelte"
  import { setTheme, getTheme } from "$lib/theme/index.svelte"
  import { themes, themeList, type ThemeId } from "$lib/theme/themes"
  import { extractError } from "$lib/utils/errors"

  let settings = $state<AppSettings>({
    downloadPath: "",
    defaultQuality: "1080p",
    maxConcurrent: 2,
    filenameTemplate: "%(title)s.%(ext)s",
    cookieBrowser: null,
    autoUpdateYtdlp: true,
    useAdvancedTemplate: false,
    templateUploaderFolder: false,
    templateUploadDate: false,
    templateVideoId: false,
    language: null,
    theme: null,
    minimizeToTray: null,
    depMode: "external",
    depOverrides: {},
    advanced: defaultAdvancedOptions(),
    setupCompleted: true,
  })

  let loading = $state(true)
  let saveError = $state<string | null>(null)
  let advancedExpanded = $state(false)
  let advanced = $state(defaultAdvancedOptions())
  const activeAdvancedCount = $derived(countActiveAdvancedOptions(advanced))

  onMount(async () => {
    try {
      const r = await commands.getSettings()
      if (r.status === "ok") { settings = r.data; advanced = settings.advanced ?? defaultAdvancedOptions() }
    } catch (e) { console.error("Failed to load settings:", e) }
    loading = false
  })

  // tauri-specta Results don't throw: check the status so a rejected save is surfaced
  // instead of the toggle silently reverting on the next launch.
  async function autoSave(): Promise<boolean> {
    saveError = null
    try {
      const result = await commands.updateSettings(settings)
      if (result.status === "error") {
        saveError = t("settings.saveFailed", { error: extractError(result.error) })
        return false
      }
      return true
    } catch (e) {
      console.error("Failed to save settings:", e)
      saveError = t("settings.saveFailed", { error: extractError(e) })
      return false
    }
  }

  async function handleMinimizeChange(e: Event) {
    const previous = settings.minimizeToTray
    settings.minimizeToTray = (e.target as HTMLInputElement).checked
    if (!(await autoSave())) settings.minimizeToTray = previous
  }

  async function handleAutoUpdateChange(e: Event) {
    const previous = settings.autoUpdateYtdlp
    settings.autoUpdateYtdlp = (e.target as HTMLInputElement).checked
    if (!(await autoSave())) settings.autoUpdateYtdlp = previous
  }

  // Language/theme stay applied locally on a failed save (a hard mid-session revert would be
  // jarring); the inline notice tells the user the choice won't survive a restart.
  async function handleLanguageChange(locale: string) {
    setLocale(locale)
    settings.language = locale
    await autoSave()
  }

  async function handleThemeChange(themeId: string) {
    setTheme(themeId as ThemeId)
    settings.theme = themeId
    await autoSave()
  }

  async function saveAdvanced() { settings.advanced = $state.snapshot(advanced); await autoSave() }
  async function resetAdvanced() {
    advanced = defaultAdvancedOptions()
    settings.advanced = $state.snapshot(advanced)
    await autoSave()
  }
  const showTooltip = (_event: MouseEvent, _text: string) => {}
  const hideTooltip = () => {}
</script>

{#if loading}
  <div class="flex justify-center py-16">
    <span class="material-symbols-outlined text-yt-primary text-3xl animate-spin">progress_activity</span>
  </div>
{:else}
  <div class="max-w-5xl mx-auto px-8 py-8 space-y-10">

    {#if saveError}
      <div class="flex items-center gap-2 text-xs text-yt-error bg-yt-error/10 border border-yt-error/30 rounded-md px-3 py-2">
        <span class="material-symbols-outlined text-[16px]">error</span>
        <span>{saveError}</span>
      </div>
    {/if}

    <!-- General Section -->
    <section>
      <h3 class="text-xs font-semibold text-yt-text-secondary uppercase tracking-wider mb-4 px-1">{t("settings.general")}</h3>
      <div class="bg-yt-surface border border-yt-border rounded-lg divide-y divide-yt-border/50 overflow-hidden">
         <!-- Minimize to Tray -->
         <div class="p-4 flex items-center justify-between gap-4">
            <div>
               <label for="minimize-tray" class="block text-sm font-medium text-yt-text mb-1">{t("settings.minimizeToTray")}</label>
               <p class="text-xs text-yt-text-secondary">{t("settings.minimizeToTrayDesc")}</p>
            </div>
            <label class="relative inline-flex items-center cursor-pointer">
              <input id="minimize-tray" type="checkbox" checked={settings.minimizeToTray === true} onchange={handleMinimizeChange} class="sr-only peer" />
              <div class="w-9 h-5 bg-yt-border peer-focus:outline-none rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-4 after:w-4 after:transition-all peer-checked:bg-yt-primary"></div>
            </label>
         </div>
         <!-- Auto-update dependencies on launch -->
         <div class="p-4 flex items-center justify-between gap-4">
            <div>
               <label for="auto-update-deps" class="block text-sm font-medium text-yt-text mb-1">{t("settings.autoUpdateDeps")}</label>
               <p class="text-xs text-yt-text-secondary">{t("settings.autoUpdateDepsDesc")}</p>
            </div>
            <label class="relative inline-flex items-center cursor-pointer">
              <input id="auto-update-deps" type="checkbox" checked={settings.autoUpdateYtdlp === true} onchange={handleAutoUpdateChange} class="sr-only peer" />
              <div class="w-9 h-5 bg-yt-border peer-focus:outline-none rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-4 after:w-4 after:transition-all peer-checked:bg-yt-primary"></div>
            </label>
         </div>
      </div>
    </section>

    <!-- Appearance -->
    <section>
      <h3 class="text-xs font-semibold text-yt-text-secondary uppercase tracking-wider mb-4 px-1">{t("settings.downloadOptions")}</h3>
      <div class="bg-yt-surface border border-yt-border rounded-lg divide-y divide-yt-border/50 overflow-hidden">
        <div class="p-4">
          <h4 class="text-sm font-medium text-yt-text mb-3">{t("download.include")}</h4>
          <div class="flex flex-wrap gap-4 text-sm text-yt-text-secondary">
            <label class="flex items-center gap-2"><input type="checkbox" bind:checked={settings.templateUploaderFolder} onchange={autoSave} class="rounded border-yt-border text-yt-primary" />{t("download.uploaderFolder")}</label>
            <label class="flex items-center gap-2"><input type="checkbox" bind:checked={settings.templateUploadDate} onchange={autoSave} class="rounded border-yt-border text-yt-primary" />{t("download.uploadDate")}</label>
            <label class="flex items-center gap-2"><input type="checkbox" bind:checked={settings.templateVideoId} onchange={autoSave} class="rounded border-yt-border text-yt-primary" />{t("download.videoId")}</label>
          </div>
        </div>
        <div class="p-4 flex items-center justify-between gap-4">
          <div><h4 class="text-sm font-medium text-yt-text">{t("download.cookie")}</h4><p class="text-xs text-yt-text-secondary">{t("settings.cookieHelp")}</p></div>
          <select bind:value={settings.cookieBrowser} onchange={autoSave} class="bg-yt-bg text-yt-text border border-yt-border rounded-md px-3 py-1.5 text-xs">
            <option value={null}>{t("settings.none")}</option>
            {#each ["chrome", "edge", "brave", "firefox"] as browser}<option value={browser}>{browser}</option>{/each}
          </select>
        </div>
        <div class="p-4 flex items-center justify-between gap-4">
          <div><h4 class="text-sm font-medium text-yt-text">{t("download.concurrent")}</h4><p class="text-xs text-yt-text-secondary">{t("settings.concurrentDesc")}</p></div>
          <div class="flex items-center gap-3"><input type="range" min="1" max="10" bind:value={settings.maxConcurrent} onchange={autoSave} class="accent-yt-primary" /><span class="text-sm font-mono text-yt-text">{settings.maxConcurrent}</span></div>
        </div>
        <div class="p-4 flex items-center justify-between gap-4">
          <div><h4 class="text-sm font-medium text-yt-text">{t("download.advanced")}</h4><p class="text-xs text-yt-text-secondary">{t("settings.advancedDesc")}</p></div>
          <button type="button" onclick={() => advancedExpanded = true} class="px-3 py-1.5 rounded-md border border-yt-border text-xs text-yt-text hover:bg-yt-highlight">{t("download.advanced")} {#if activeAdvancedCount > 0}({activeAdvancedCount}){/if}</button>
        </div>
      </div>
    </section>

    <!-- Appearance -->
    <section>
      <h3 class="text-xs font-semibold text-yt-text-secondary uppercase tracking-wider mb-4 px-1">{t("settings.appearance")}</h3>
      <div class="bg-yt-surface border border-yt-border rounded-lg divide-y divide-yt-border/50 overflow-hidden">
         <!-- Language -->
         <div class="p-4 flex items-center justify-between gap-4">
            <label for="language-select" class="block text-sm font-medium text-yt-text">{t("settings.language")}</label>
            <select
              id="language-select"
              class="bg-yt-bg text-yt-text border border-yt-border rounded-md px-3 py-1.5 text-xs focus:ring-1 focus:ring-yt-primary focus:outline-none"
              value={getLocale()}
              onchange={(e) => handleLanguageChange((e.target as HTMLSelectElement).value)}
            >
              {#each supportedLocales as loc}
                <option value={loc.code}>{loc.name}</option>
              {/each}
            </select>
         </div>

         <!-- Theme -->
         <div class="p-4">
            <h4 class="block text-sm font-medium text-yt-text mb-3">{t("settings.theme")}</h4>
            <div class="grid grid-cols-4 gap-3">
              {#each themeList as themeItem}
                <button
                  class="flex flex-col items-center gap-2 p-3 rounded-lg border transition-all {getTheme() === themeItem.id ? 'border-yt-primary bg-yt-primary/5 ring-1 ring-yt-primary' : 'border-yt-border hover:bg-yt-highlight'}"
                  onclick={() => handleThemeChange(themeItem.id)}
                >
                  <div class="flex gap-1">
                    <div class="w-3 h-3 rounded-full border border-black/10" style="background-color: {themes[themeItem.id].primary}"></div>
                    <div class="w-3 h-3 rounded-full border border-black/10" style="background-color: {themes[themeItem.id].bg}"></div>
                    <div class="w-3 h-3 rounded-full border border-black/10" style="background-color: {themes[themeItem.id].surface}"></div>
                  </div>
                  <span class="text-[10px] text-yt-text font-medium">{t(themeItem.labelKey)}</span>
                </button>
              {/each}
            </div>
         </div>
      </div>
    </section>


    <section aria-labelledby="about-heading">
      <h3 id="about-heading" class="mb-4 px-1 text-xs font-semibold uppercase tracking-wider text-yt-text-secondary">Acerca de</h3>
      <div class="space-y-4 rounded-lg border border-yt-border bg-yt-surface p-5 text-sm leading-relaxed text-yt-text-secondary">
        <h4 class="text-lg font-semibold text-yt-text">Sobre nosotros</h4>
        <p>En <strong class="text-yt-text">YouDownloader</strong>, creemos que tu música debe acompañarte en cada momento. Creamos un espacio para descargar, organizar y reproducir tus canciones favoritas desde una misma aplicación.</p>
        <p>Nuestra misión es ofrecer una experiencia musical moderna, intuitiva y personal, combinando tecnología y un diseño sencillo que te permita disfrutar de tu biblioteca a tu manera.</p>
        <p>Trabajamos constantemente para incorporar nuevas funciones y mejorar cada detalle: desde la organización de tus canciones y carpetas hasta un reproductor que se llena de los colores de tu música.</p>
        <p>Más que una herramienta de descarga, YouDownloader busca ser tu espacio musical, donde cada canción y cada recuerdo estén a un solo clic.</p>
        <p class="font-semibold text-yt-text">YouDownloader — Tu música. Tu espacio. Tu ritmo.</p>
        <p class="border-t border-yt-border pt-4 font-medium text-yt-text">By Jonathan (JTechStore)</p>
      </div>
    </section>

  </div>
  {#if advancedExpanded}
    <AdvancedOptionsDrawer
      bind:advanced
      {activeAdvancedCount}
      onClose={() => (advancedExpanded = false)}
      onSave={saveAdvanced}
      onReset={resetAdvanced}
      {showTooltip}
      {hideTooltip}
    />
  {/if}
{/if}
