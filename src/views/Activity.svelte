<script lang="ts">
  import { api } from "../lib/api";
  import { app, ui } from "../lib/state.svelte";
  import BatchCard from "../components/BatchCard.svelte";
  import { Trash2, OctagonX } from "lucide-svelte";

  const running = $derived(app.jobs.some((b) => b.items.some((i) => i.status === "running" || i.status === "queued")));
</script>

<section class="page">
  <header class="row">
    <div class="grow">
      <h1>Activity</h1>
      <p class="muted">Everything Forma has made this session.</p>
    </div>
    {#if running}<button class="btn" onclick={() => api.cancel()}><OctagonX size={15} /> Stop all</button>{/if}
    <button class="btn" disabled={!app.jobs.length} onclick={() => api.clearJobs()}><Trash2 size={15} /> Clear finished</button>
  </header>
  {#if !app.jobs.length}
    <div class="empty muted">Nothing yet. Conversions and tool results appear here.</div>
  {/if}
  <div class="col">
    {#each app.jobs as b (b.id)}<BatchCard batch={b} onfix={() => (ui.page = "settings")} />{/each}
  </div>
</section>

<style>
  .page { max-width: 880px; margin: 0 auto; padding: 44px 32px 40px; display: flex; flex-direction: column; gap: 14px; }
  .empty { padding: 60px 0; text-align: center; border: 1px dashed var(--line-strong); border-radius: 14px; }
</style>
