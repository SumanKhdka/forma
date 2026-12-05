<script lang="ts">
  import { api, baseName, type Batch } from "../lib/api";
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import Progress from "./Progress.svelte";
  import Icon from "./Icon.svelte";
  import { CircleCheck, CircleX, Ban, LoaderCircle, Clock, FolderOpen, ExternalLink, X, ClipboardCopy } from "lucide-svelte";

  let { batch, onfix }: { batch: Batch; onfix?: () => void } = $props();

  const running = $derived(batch.items.some((i) => i.status === "running" || i.status === "queued"));
  const progress = $derived(batch.items.reduce((a, i) => a + (i.status === "done" || i.status === "failed" || i.status === "cancelled" ? 1 : i.progress), 0) / Math.max(1, batch.items.length));
  const failed = $derived(batch.items.filter((i) => i.status === "failed").length);
  const ago = $derived.by(() => {
    const s = Math.round((Date.now() - (batch.finished ?? batch.started)) / 1000);
    return s < 60 ? "just now" : s < 3600 ? `${Math.round(s / 60)} min ago` : new Date(batch.started).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  });
</script>

<article class="card batch">
  <header class="row">
    <div class="kind"><Icon id={batch.kind === "convert" ? "picture" : batch.kind} size={16} /></div>
    <div class="grow">
      <h3>{batch.title}</h3>
      <p class="small muted">
        {batch.items.length === 1 ? batch.items[0].name : `${batch.items.length} files`}
        · {running ? `${Math.round(progress * 100)}%` : failed ? `${failed} failed` : ago}
      </p>
    </div>
    {#if running}
      <button class="btn small ghost" onclick={() => api.cancel(batch.id)}><X size={14} /> Stop</button>
    {/if}
  </header>
  {#if running}<Progress value={progress} />{/if}
  <ul>
    {#each batch.items as item, i (i)}
      <li>
        <div class="row">
          <span class="state {item.status}">
            {#if item.status === "done"}<CircleCheck size={15} />
            {:else if item.status === "failed"}<CircleX size={15} />
            {:else if item.status === "cancelled"}<Ban size={15} />
            {:else if item.status === "running"}<LoaderCircle size={15} class="spin" />
            {:else}<Clock size={15} />{/if}
          </span>
          <span class="grow ellipsis">{item.outputs.length === 1 ? baseName(item.outputs[0]) : item.name}</span>
          {#if item.status === "running" && batch.items.length > 1}<span class="small muted">{Math.round(item.progress * 100)}%</span>{/if}
          {#if item.text}
            <button class="btn small ghost" onclick={() => writeText(item.text!)}><ClipboardCopy size={14} /> Copy</button>
          {/if}
          {#if item.outputs.length === 1}
            <button class="btn small ghost icon" title="Open" onclick={() => api.openPath(item.outputs[0])}><ExternalLink size={14} /></button>
          {/if}
          {#if item.outputs.length}
            <button class="btn small ghost icon" title="Show in folder" onclick={() => api.reveal(item.outputs[0])}><FolderOpen size={14} /></button>
          {/if}
        </div>
        {#if item.outputs.length > 1}
          <p class="small muted indent">{item.outputs.length} files · {baseName(item.outputs[0])}…</p>
        {/if}
        {#if item.error}
          <p class="small error indent">{item.error}
            {#if item.needsFfmpeg && onfix}<button class="link" onclick={onfix}>Set up FFmpeg</button>{/if}
          </p>
        {/if}
        {#if item.text}<pre class="mono indent">{item.text}</pre>{/if}
      </li>
    {/each}
  </ul>
</article>

<style>
  .batch { padding: 12px 14px; display: flex; flex-direction: column; gap: 10px; }
  .kind { width: 30px; height: 30px; border-radius: 8px; display: grid; place-items: center; background: var(--panel-2); color: var(--indigo); }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
  li { font-size: 12.5px; }
  .state { display: grid; place-items: center; color: var(--faint); }
  .state.done { color: var(--ok); }
  .state.failed { color: var(--bad); }
  .state.running { color: var(--indigo); }
  .indent { margin: 2px 0 0 23px; }
  .error { color: var(--bad); }
  pre { margin: 4px 0 0 23px; padding: 8px; border-radius: 8px; background: var(--panel-2); white-space: pre-wrap; word-break: break-all; user-select: text; -webkit-user-select: text; }
  .link { border: 0; background: none; color: var(--indigo); cursor: pointer; padding: 0 0 0 6px; font-weight: 600; }
  :global(.spin) { animation: spin 0.9s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
