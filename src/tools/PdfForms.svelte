<script lang="ts">
  import { untrack } from "svelte";
  import { api } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import Segmented from "../components/Segmented.svelte";
  import { RotateCcw, RotateCw, Trash2, Undo2, ChevronLeft, ChevronRight, Copy } from "lucide-svelte";

  let { id, files, request = $bindable() }: { id: string; files: string[]; request: Record<string, unknown> | null } = $props();

  let counts = $state<number[]>([]);
  let error = $state<string | null>(null);
  $effect(() => {
    Promise.all(files.map((f) => api.pdfPages(f))).then((c) => (counts = c)).catch((e) => (error = String(e)));
  });
  const total = $derived(counts.reduce((a, b) => a + b, 0));

  // Thumbnails, cached per page.
  let thumbs = $state<Record<number, string>>({});
  function thumb(page: number) {
    if (thumbs[page] || !app.info?.pdfium) return;
    thumbs[page] = "";
    api.pdfPage(files[0], page, 260).then((u) => (thumbs[page] = u)).catch(() => {});
  }

  // Arrange
  type Pick = { source: number; page: number; rotate: number; key: number };
  let picks = $state<Pick[]>([]);
  let nextKey = 0;
  $effect(() => {
    if (id === "pagesPdf" && counts.length && !picks.length) picks = Array.from({ length: counts[0] }, (_, page) => ({ source: 0, page, rotate: 0, key: nextKey++ }));
  });
  let dragFrom = $state<number | null>(null);
  function move(from: number, to: number) {
    if (from === to) return;
    const next = [...picks];
    const [x] = next.splice(from, 1);
    next.splice(to, 0, x);
    picks = next;
  }

  $effect(() => {
    const pages = picks.map((p) => p.page);
    untrack(() => pages.forEach(thumb));
  });

  // Split
  let splitMode = $state<"each" | "ranges">("each");
  let ranges = $state("");

  // Markup
  type Mark =
    | { kind: "highlight" | "box"; page: number; x: number; y: number; w: number; h: number; color: string; filled?: boolean }
    | { kind: "ink"; page: number; points: [number, number][]; color: string; width: number }
    | { kind: "text"; page: number; x: number; y: number; size: number; text: string; color: string };
  let marks = $state<Mark[]>([]);
  let page = $state(0);
  let pageImage = $state<string | null>(null);
  let ratio = $state(1.294);
  let pen = $state<"highlight" | "ink" | "text" | "box" | "whiteout">("highlight");
  let color = $state("#ffd400");
  let textSize = $state(0.026);
  let svg: SVGSVGElement | undefined = $state();
  let drawing: Mark | null = $state(null);
  let anchor = { x: 0, y: 0 };

  $effect(() => {
    if (id !== "markupPdf" || !app.info?.pdfium) return;
    const p = page;
    pageImage = null;
    api.pdfPage(files[0], p, 1100).then((u) => {
      const img = new Image();
      img.onload = () => { ratio = img.naturalHeight / img.naturalWidth; pageImage = u; };
      img.src = u;
    }).catch((e) => (error = String(e)));
  });
  $effect(() => {
    if (pen === "highlight" && !["#ffd400", "#7cf29c", "#7cd3ff", "#ff9bd2"].includes(color)) color = "#ffd400";
    if ((pen === "ink" || pen === "text" || pen === "box") && color === "#ffd400") color = "#e5243b";
  });

  function at(e: PointerEvent) {
    const r = svg!.getBoundingClientRect();
    return { x: Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)), y: Math.min(1, Math.max(0, (e.clientY - r.top) / r.height)) };
  }
  function down(e: PointerEvent) {
    const p = at(e);
    if (pen === "text") {
      const text = prompt("Text to add");
      if (text?.trim()) marks = [...marks, { kind: "text", page, x: p.x, y: p.y, size: textSize, text, color }];
      return;
    }
    svg!.setPointerCapture(e.pointerId);
    anchor = p;
    if (pen === "ink") drawing = { kind: "ink", page, points: [[p.x, p.y]], color, width: 2.2 };
    else drawing = { kind: pen === "highlight" ? "highlight" : "box", page, x: p.x, y: p.y, w: 0, h: 0, color: pen === "whiteout" ? "#ffffff" : color, filled: pen === "whiteout" };
  }
  function moveTo(e: PointerEvent) {
    if (!drawing) return;
    const p = at(e);
    if (drawing.kind === "ink") drawing.points = [...drawing.points, [p.x, p.y]];
    else if (drawing.kind === "highlight" || drawing.kind === "box") {
      drawing.x = Math.min(anchor.x, p.x); drawing.y = Math.min(anchor.y, p.y);
      drawing.w = Math.abs(p.x - anchor.x); drawing.h = Math.abs(p.y - anchor.y);
    }
  }
  function up() {
    if (!drawing) return;
    const d = drawing;
    const keep = d.kind === "ink" ? d.points.length > 1 : d.kind === "highlight" || d.kind === "box" ? d.w > 0.004 && d.h > 0.004 : true;
    if (keep) marks = [...marks, $state.snapshot(d) as Mark];
    drawing = null;
  }
  const pageMarks = $derived([...marks.filter((m) => m.page === page), ...(drawing ? [drawing] : [])]);
  const H = $derived(1000 * ratio);

  $effect(() => {
    request = (() => {
      switch (id) {
        case "mergePdf": return files.length >= 2 ? { files } : null;
        case "splitPdf": return splitMode === "each" ? { file: files[0], ranges: "" } : ranges.trim() ? { file: files[0], ranges } : null;
        case "pagesPdf": return picks.length ? { files, picks: picks.map(({ source, page, rotate }) => ({ source, page, rotate })) } : null;
        case "markupPdf": return marks.length ? { file: files[0], marks: $state.snapshot(marks) } : null;
      }
      return null;
    })();
  });
</script>

{#if error}<p class="small" style="color: var(--bad)">{error}</p>{/if}

{#if id === "mergePdf"}
  <p class="muted">Documents are joined in the order listed — drag to reorder. {#if total}{total} pages in all.{/if}</p>
{:else if id === "splitPdf"}
  <Segmented bind:value={splitMode} options={[["each", "One file per page"], ["ranges", "By ranges"]]} />
  {#if splitMode === "ranges"}
    <label class="field"><span>Page ranges</span><input class="input mono" placeholder="1-3, 4, 5-" bind:value={ranges} /></label>
    <p class="small muted">Each range becomes its own PDF. “5-” means page 5 to the end.{#if counts[0]} This document has {counts[0]} pages.{/if}</p>
  {:else if counts[0]}
    <p class="small muted">Makes {counts[0]} PDFs in a new folder.</p>
  {/if}
{:else if id === "pagesPdf"}
  {#if !app.info?.pdfium}<p class="small muted">Page previews need the bundled PDF renderer; you can still arrange by number.</p>{/if}
  <div class="row"><span class="grow muted small">{picks.length} of {counts[0] ?? 0} pages · drag to reorder</span>
    <button class="btn small ghost" onclick={() => (picks = [])}><Undo2 size={14} /> Reset</button></div>
  <div class="pages">
    {#each picks as p, i (p.key)}
      <div class="page" role="listitem" draggable="true" class:dragging={dragFrom === i}
        ondragstart={() => (dragFrom = i)} ondragover={(e) => { if (dragFrom !== null) { e.preventDefault(); move(dragFrom, i); dragFrom = i; } }} ondragend={() => (dragFrom = null)}>
        <div class="sheet">
          {#if thumbs[p.page]}<img src={thumbs[p.page]} alt="Page {p.page + 1}" style:transform="rotate({p.rotate}deg)" />{:else}<span class="num">{p.page + 1}</span>{/if}
        </div>
        <div class="row tools">
          <span class="small muted grow">p. {p.page + 1}</span>
          <button class="btn ghost small icon" aria-label="Rotate left" onclick={() => (p.rotate = (p.rotate + 270) % 360)}><RotateCcw size={13} /></button>
          <button class="btn ghost small icon" aria-label="Rotate right" onclick={() => (p.rotate = (p.rotate + 90) % 360)}><RotateCw size={13} /></button>
          <button class="btn ghost small icon" aria-label="Duplicate" onclick={() => (picks = [...picks.slice(0, i + 1), { ...p, key: nextKey++ }, ...picks.slice(i + 1)])}><Copy size={13} /></button>
          <button class="btn ghost small icon" aria-label="Remove" onclick={() => (picks = picks.filter((x) => x.key !== p.key))}><Trash2 size={13} /></button>
        </div>
      </div>
    {/each}
  </div>
{:else if id === "markupPdf"}
  {#if !app.info?.pdfium}
    <p class="muted">Marking up needs the bundled PDF renderer (PDFium), which wasn't found. Run <span class="mono">pnpm pdfium</span> when building from source.</p>
  {:else}
    <div class="row toolbar">
      <Segmented bind:value={pen} options={[["highlight", "Highlight"], ["ink", "Draw"], ["text", "Text"], ["box", "Box"], ["whiteout", "White-out"]]} />
      {#if pen !== "whiteout"}
        {#each pen === "highlight" ? ["#ffd400", "#7cf29c", "#7cd3ff", "#ff9bd2"] : ["#e5243b", "#1d4ed8", "#111111", "#16a34a"] as c (c)}
          <button class="swatch" class:on={color === c} style:background={c} aria-label="Colour {c}" onclick={() => (color = c)}></button>
        {/each}
      {/if}
      {#if pen === "text"}<Segmented bind:value={textSize} options={[[0.018, "S"], [0.026, "M"], [0.04, "L"]]} />{/if}
      <span class="grow"></span>
      <button class="btn small" disabled={!marks.length} onclick={() => (marks = marks.slice(0, -1))}><Undo2 size={14} /> Undo</button>
    </div>
    <div class="viewer">
      {#if pageImage}
        <div class="paper">
          <img src={pageImage} alt="Page {page + 1}" />
          <svg bind:this={svg} viewBox="0 0 1000 {H}" onpointerdown={down} onpointermove={moveTo} onpointerup={up} role="application" aria-label="Drawing surface"
            style:cursor={pen === "text" ? "text" : "crosshair"}>
            {#each pageMarks as m, i (i)}
              {#if m.kind === "highlight"}<rect x={m.x * 1000} y={m.y * H} width={m.w * 1000} height={m.h * H} fill={m.color} opacity="0.38" style="mix-blend-mode: multiply" />
              {:else if m.kind === "box"}<rect x={m.x * 1000} y={m.y * H} width={m.w * 1000} height={m.h * H} fill={m.filled ? m.color : "none"} stroke={m.filled ? "#ccc" : m.color} stroke-width={m.filled ? 0.5 : 3} />
              {:else if m.kind === "ink"}<polyline points={m.points.map(([x, y]) => `${x * 1000},${y * H}`).join(" ")} fill="none" stroke={m.color} stroke-width="3.4" stroke-linecap="round" stroke-linejoin="round" />
              {:else if m.kind === "text"}{#each m.text.split("\n") as line, l (l)}<text x={m.x * 1000} y={m.y * H + (l + 0.8) * m.size * 1000 * 1.25} font-size={m.size * 1000} fill={m.color} font-family="Helvetica, Arial, sans-serif">{line}</text>{/each}{/if}
            {/each}
          </svg>
        </div>
      {:else}<div class="loading muted">Rendering page…</div>{/if}
    </div>
    <div class="row center">
      <button class="btn small icon" aria-label="Previous page" disabled={page === 0} onclick={() => page--}><ChevronLeft size={15} /></button>
      <span class="small">Page {page + 1} of {counts[0] ?? "…"}</span>
      <button class="btn small icon" aria-label="Next page" disabled={page >= (counts[0] ?? 1) - 1} onclick={() => page++}><ChevronRight size={15} /></button>
      <span class="small muted">· {marks.length} mark{marks.length === 1 ? "" : "s"}</span>
    </div>
    <p class="small faint">Marks are drawn into the page, so they print and show in every PDF viewer. White-out covers but doesn't remove the text underneath.</p>
  {/if}
{/if}

<style>
  .pages { display: grid; grid-template-columns: repeat(auto-fill, minmax(132px, 1fr)); gap: 12px; }
  .page { display: flex; flex-direction: column; gap: 4px; cursor: grab; }
  .page.dragging { opacity: 0.4; }
  .sheet { aspect-ratio: 0.77; border-radius: 6px; background: white; border: 1px solid var(--line-strong); display: grid; place-items: center; overflow: hidden; box-shadow: var(--shadow); }
  .sheet img { max-width: 100%; max-height: 100%; transition: transform 0.2s; }
  .num { font-size: 28px; font-weight: 700; color: #bbb; }
  .tools { gap: 0; }
  .toolbar { flex-wrap: wrap; }
  .swatch { width: 20px; height: 20px; border-radius: 50%; border: 2px solid transparent; box-shadow: 0 0 0 1px var(--line-strong); cursor: pointer; }
  .swatch.on { border-color: var(--panel); box-shadow: 0 0 0 2px var(--indigo); }
  .viewer { display: grid; place-items: center; background: var(--panel-2); border-radius: 12px; padding: 16px; border: 1px solid var(--line); }
  .paper { position: relative; width: min(100%, 680px); box-shadow: 0 6px 30px rgba(0, 0, 0, 0.2); }
  .paper img { display: block; width: 100%; }
  .paper svg { position: absolute; inset: 0; width: 100%; height: 100%; touch-action: none; }
  .loading { height: 300px; display: grid; place-items: center; }
  .center { justify-content: center; }
</style>
