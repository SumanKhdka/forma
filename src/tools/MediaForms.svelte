<script lang="ts">
  import { api, clock, parseClock, type FileInfo, type Region } from "../lib/api";
  import RangeBar from "../components/RangeBar.svelte";
  import MediaPreview from "../components/MediaPreview.svelte";
  import RegionCanvas from "../components/RegionCanvas.svelte";
  import Segmented from "../components/Segmented.svelte";
  import Slider from "../components/Slider.svelte";
  import { Plus, X } from "lucide-svelte";

  let { id, files, request = $bindable() }: { id: string; files: string[]; request: Record<string, unknown> | null } = $props();

  let info = $state<FileInfo | null>(null);
  let current = $state(0);
  let start = $state(0);
  let end = $state(0);
  $effect(() => {
    api.inspect(files[0]).then((i) => {
      info = i;
      end = i.duration ?? 0;
    });
  });
  const duration = $derived(info?.duration ?? 0);
  const isVideo = $derived(info?.family === "movie");

  // Trim
  let fadeIn = $state(0);
  let fadeOut = $state(0);
  // Frame regions (crop/redact video)
  let frame = $state<string | null>(null);
  let crop = $state<Region[]>([]);
  let areas = $state<Region[]>([]);
  let style = $state<"blur" | "pixelate" | "black">("blur");
  let whole = $state(true);
  $effect(() => {
    if (id !== "cropVideo" && id !== "redactVideo") return;
    if (!duration) return;
    const at = Math.min(current, Math.max(0, duration - 0.1));
    const t = setTimeout(() => api.videoFrame(files[0], at, 1280).then((u) => (frame = u)).catch(() => {}), 150);
    return () => clearTimeout(t);
  });
  // Speed
  let factor = $state(2);
  let keepAudio = $state(true);
  // Frames
  let every = $state(1);
  let frameFormat = $state<"jpg" | "png">("jpg");
  // Split
  let splitBy = $state<"parts" | "cuts">("parts");
  let parts = $state(2);
  let cuts = $state<number[]>([]);
  // Audio
  let loudness = $state(-16);
  let visual = $state({ style: "wave", color: "#fbb413", width: 1280, height: 720 });
  let channels = $state("mono");
  let ranges = $state<[number, number][]>([]);
  let tone = $state(true);
  let cutText = $state("");

  $effect(() => {
    const f = files[0];
    request = (() => {
      switch (id) {
        case "trimVideo":
        case "trimAudio":
          return duration && end > start ? { file: f, start, end, fadeIn, fadeOut } : null;
        case "cropVideo": return crop.length ? { file: f, region: crop[0] } : null;
        case "speed": return { file: f, factor, keepAudio };
        case "join": return { files };
        case "frames": return { file: f, every, format: frameFormat };
        case "splitVideo": return splitBy === "parts" ? { file: f, parts } : cuts.length ? { file: f, cuts } : null;
        case "redactVideo": return areas.length ? { file: f, regions: areas, style, window: whole ? null : [start, end] } : null;
        case "normalize": return { files, loudness };
        case "visualize": return { file: f, ...visual };
        case "channels": return { files, mode: channels };
        case "bleep": return ranges.length ? { file: f, ranges, tone } : null;
      }
      return null;
    })();
  });

  function addCut() {
    const t = parseClock(cutText) ?? current;
    if (t > 0 && t < duration && !cuts.includes(t)) cuts = [...cuts, t].sort((a, b) => a - b);
    cutText = "";
  }
  const estimate = $derived(duration && every > 0 ? Math.floor(duration / every) : 0);
</script>

{#if ["trimVideo", "trimAudio", "bleep"].includes(id)}
  <MediaPreview path={files[0]} bind:current video={isVideo} />
  {#if duration}
    <RangeBar {duration} bind:start bind:end bind:current {ranges} />
  {:else}<p class="small muted">Reading the file…</p>{/if}
  {#if id === "bleep"}
    <div class="row">
      <button class="btn" disabled={!duration} onclick={() => (ranges = [...ranges, [start, end] as [number, number]].sort((a, b) => a[0] - b[0]))}><Plus size={14} /> Bleep {clock(start)}–{clock(end)}</button>
      <label class="row"><input type="checkbox" bind:checked={tone} /> Beep tone (otherwise silence)</label>
    </div>
    {#each ranges as r, i (i)}
      <div class="chip">{clock(r[0])} – {clock(r[1])}<button class="btn ghost small icon" aria-label="Remove" onclick={() => (ranges = ranges.filter((_, k) => k !== i))}><X size={12} /></button></div>
    {/each}
    <p class="small muted">Select a stretch with the handles, then add it. Add as many as you need.</p>
  {:else}
    <div class="row gap">
      <div class="grow"><Slider label="Fade in" bind:value={fadeIn} min={0} max={5} step={0.1} format={(v) => `${v.toFixed(1)} s`} /></div>
      <div class="grow"><Slider label="Fade out" bind:value={fadeOut} min={0} max={5} step={0.1} format={(v) => `${v.toFixed(1)} s`} /></div>
    </div>
  {/if}
{:else if id === "cropVideo" || id === "redactVideo"}
  {#if frame}
    {#if id === "cropVideo"}
      <RegionCanvas src={frame} bind:regions={crop} />
    {:else}
      <div class="row"><span class="small muted">Cover with</span><Segmented bind:value={style} options={[["blur", "Blur"], ["pixelate", "Pixelate"], ["black", "Black box"]]} /></div>
      <RegionCanvas src={frame} bind:regions={areas} multi tint={style === "black" ? "rgba(0,0,0,.85)" : "rgba(250, 100, 3, .3)"} />
    {/if}
  {:else}<div class="still muted">Loading frame…</div>{/if}
  {#if duration}
    <label class="field"><span>Preview at {clock(current)}</span><input type="range" min="0" max={duration} step="0.1" bind:value={current} /></label>
  {/if}
  {#if id === "redactVideo"}
    <label class="row"><input type="checkbox" bind:checked={whole} /> Hide for the whole video</label>
    {#if !whole && duration}<RangeBar {duration} bind:start bind:end bind:current />{/if}
    <p class="small muted">Areas stay where you draw them; they don't follow moving objects.</p>
  {:else}
    <p class="small muted">{crop.length && info?.width ? `Result about ${Math.round(crop[0].w * info.width / 2) * 2} × ${Math.round(crop[0].h * (info.height ?? 0) / 2) * 2}` : "Drag across the frame to choose what to keep."}</p>
  {/if}
{:else if id === "speed"}
  <MediaPreview path={files[0]} bind:current video={isVideo} />
  <div class="row"><Segmented bind:value={factor} options={[[0.25, "¼×"], [0.5, "½×"], [0.75, "¾×"], [1.5, "1.5×"], [2, "2×"], [4, "4×"], [8, "8×"]]} /></div>
  <Slider label="Speed" bind:value={factor} min={0.1} max={16} step={0.05} format={(v) => `${v}×`} />
  <label class="row"><input type="checkbox" bind:checked={keepAudio} /> Keep sound (pitch is preserved)</label>
  {#if duration}<p class="small muted">{clock(duration)} → {clock(duration / factor)}</p>{/if}
{:else if id === "join"}
  <p class="muted">Clips play in the order listed — drag to reorder. Each is fitted to the first clip's size, with black bars if needed.</p>
{:else if id === "frames"}
  <MediaPreview path={files[0]} bind:current />
  <div class="row gap">
    <div class="grow"><Slider label="One frame every" bind:value={every} min={0.1} max={30} step={0.1} format={(v) => `${v.toFixed(1)} s`} /></div>
    <label class="field"><span>Format</span><Segmented bind:value={frameFormat} options={[["jpg", "JPEG"], ["png", "PNG"]]} /></label>
  </div>
  {#if estimate}<p class="small muted">About {estimate} pictures, saved in a new folder.</p>{/if}
{:else if id === "splitVideo"}
  <MediaPreview path={files[0]} bind:current video={isVideo} />
  <Segmented bind:value={splitBy} options={[["parts", "Equal parts"], ["cuts", "At times"]]} />
  {#if splitBy === "parts"}
    <Slider label="Parts" bind:value={parts} min={2} max={20} step={1} />
    {#if duration}<p class="small muted">{parts} parts of {clock(duration / parts)}</p>{/if}
  {:else}
    {#if duration}<RangeBar {duration} start={0} end={duration} bind:current marks={cuts} />{/if}
    <div class="row">
      <input class="input mono" placeholder={clock(current)} bind:value={cutText} onkeydown={(e) => e.key === "Enter" && addCut()} />
      <button class="btn" onclick={addCut}><Plus size={14} /> Cut here</button>
    </div>
    <div class="row wrap">
      {#each cuts as c, i (c)}<span class="chip">{clock(c)}<button class="btn ghost small icon" aria-label="Remove" onclick={() => (cuts = cuts.filter((_, k) => k !== i))}><X size={12} /></button></span>{/each}
    </div>
  {/if}
{:else if id === "normalize"}
  <div class="field"><span>Target loudness</span>
    <Segmented bind:value={loudness} options={[[-14, "Streaming −14"], [-16, "Podcast −16"], [-19, "Voice −19"], [-23, "Broadcast −23"]]} />
  </div>
  <p class="small muted">Measures in LUFS and limits peaks to −1.5 dBTP. Applies to all {files.length} files.</p>
{:else if id === "visualize"}
  <div class="field"><span>Style</span><Segmented bind:value={visual.style} options={[["wave", "Waveform"], ["bars", "Bars"], ["spectrum", "Spectrum"]]} /></div>
  {#if visual.style !== "spectrum"}
    <div class="row"><input type="color" bind:value={visual.color} aria-label="Colour" /><span class="small muted">Colour</span></div>
  {/if}
  <div class="field"><span>Size</span>
    <Segmented value={`${visual.width}x${visual.height}`} options={[["1280x720", "Landscape 720p"], ["1920x1080", "1080p"], ["1080x1080", "Square"], ["1080x1920", "Vertical"]]}
      onchange={(v) => { const [w, h] = v.split("x").map(Number); visual.width = w; visual.height = h; }} />
  </div>
  <p class="small muted">Makes an MP4 with the sound and a moving picture — handy for sharing audio where only video is allowed.</p>
{:else if id === "channels"}
  <div class="field"><span>Channels</span>
    <Segmented bind:value={channels} options={[["mono", "Mix to mono"], ["stereo", "Make stereo"], ["left", "Left only"], ["right", "Right only"], ["swap", "Swap sides"]]} />
  </div>
{/if}

<style>
  .gap { gap: 18px; align-items: flex-end; }
  .wrap { flex-wrap: wrap; }
  .still { height: 220px; display: grid; place-items: center; border-radius: 12px; background: var(--panel-2); }
  .chip { align-self: flex-start; }
</style>
