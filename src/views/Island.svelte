<script lang="ts">
  import { onMount, tick } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { api, baseName, type Batch } from "../lib/api";
  import { X, CircleCheck, CircleX, FolderOpen } from "lucide-svelte";

  let jobs = $state<Batch[]>([]);
  let dismissed = $state(new Set<number>());
  let now = $state(Date.now());
  let box: HTMLDivElement | undefined = $state();

  const running = (b: Batch) => b.items.some((i) => i.status === "running" || i.status === "queued");
  const failures = (b: Batch) => b.items.filter((i) => i.status === "failed").length;
  const progress = (b: Batch) =>
    b.items.reduce((a, i) => a + (["done", "failed", "cancelled"].includes(i.status) ? 1 : i.progress), 0) / Math.max(1, b.items.length);

  /** Running work, anything that failed, and finished work for three seconds. */
  const visible = $derived(
    jobs.filter((b) => !dismissed.has(b.id) && (running(b) || failures(b) > 0 || (b.finished !== null && now - b.finished < 3000))).slice(0, 3),
  );

  async function fit() {
    await tick();
    const h = box ? Math.ceil(box.getBoundingClientRect().height) + 4 : 0;
    await api.islandFit(h, visible.length > 0);
  }

  $effect(() => { visible; fit(); });

  onMount(() => {
    api.jobs().then((j) => (jobs = j));
    const off = listen<Batch[]>("jobs", (e) => (jobs = e.payload));
    const timer = setInterval(() => (now = Date.now()), 500);
    return () => { off.then((f) => f()); clearInterval(timer); };
  });
</script>

<div class="island" bind:this={box}>
  {#each visible as b (b.id)}
    {@const p = progress(b)}
    {@const fail = failures(b)}
    {@const out = b.items.flatMap((i) => i.outputs)}
    <div class="row">
      <div class="ring" style:--p={p} class:done={!running(b) && !fail} class:fail={fail > 0}>
        {#if !running(b) && !fail}<CircleCheck size={16} />{:else if !running(b)}<CircleX size={16} />{/if}
      </div>
      <div class="text">
        <strong>{b.title}</strong>
        <span>
          {#if running(b)}{b.items.length === 1 ? b.items[0].name : `${b.items.length} files`} · {Math.round(p * 100)}%
          {:else if fail}{b.items.find((i) => i.error)?.error}
          {:else}{out.length === 1 ? baseName(out[0]) : `${out.length} files ready`}{/if}
        </span>
      </div>
      {#if out.length && !running(b)}
        <button title="Show in folder" onclick={() => api.reveal(out[0])}><FolderOpen size={14} /></button>
      {/if}
      <button title={running(b) ? "Stop" : "Dismiss"} onclick={() => (running(b) ? api.cancel(b.id) : (dismissed = new Set([...dismissed, b.id])))}><X size={14} /></button>
    </div>
  {/each}
</div>

<style>
  .island {
    margin: 0 auto; width: 392px; padding: 8px; display: flex; flex-direction: column; gap: 4px;
    background: rgba(20, 16, 13, 0.95); color: white; border-radius: 22px; border: 1px solid rgba(255, 255, 255, 0.08);
    font: 12px/1.3 -apple-system, BlinkMacSystemFont, sans-serif;
  }
  .island:empty { display: none; }
  .row { display: flex; align-items: center; gap: 10px; padding: 4px 4px 4px 6px; }
  .ring {
    width: 26px; height: 26px; border-radius: 50%; flex-shrink: 0; display: grid; place-items: center;
    background: conic-gradient(#fbb413 calc(var(--p) * 360deg), rgba(255, 255, 255, 0.12) 0);
    -webkit-mask: radial-gradient(circle, transparent 8px, black 8.5px);
    mask: radial-gradient(circle, transparent 8px, black 8.5px);
  }
  .ring.done { background: none; -webkit-mask: none; mask: none; color: #2fbf71; }
  .ring.fail { background: none; -webkit-mask: none; mask: none; color: #ef4b5c; }
  .text { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .text strong { font-weight: 650; }
  .text span { color: rgba(255, 255, 255, 0.6); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  button { border: 0; background: rgba(255, 255, 255, 0.08); color: white; width: 24px; height: 24px; border-radius: 50%; display: grid; place-items: center; cursor: pointer; }
  button:hover { background: rgba(255, 255, 255, 0.18); }
</style>
