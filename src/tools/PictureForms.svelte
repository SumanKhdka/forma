<script lang="ts">
  import { api, type Region } from "../lib/api";
  import RegionCanvas from "../components/RegionCanvas.svelte";
  import Slider from "../components/Slider.svelte";
  import Segmented from "../components/Segmented.svelte";
  import { RotateCcw, RotateCw, FlipHorizontal2, FlipVertical2 } from "lucide-svelte";

  let { id, files, request = $bindable() }: { id: string; files: string[]; request: Record<string, unknown> | null } = $props();

  let src = $state<string | null>(null);
  let size = $state({ w: 0, h: 0 });
  $effect(() => {
    api.preview(files[0], 1400).then((u) => (src = u)).catch(() => (src = null));
    api.inspect(files[0]).then((i) => (size = { w: i.width ?? 0, h: i.height ?? 0 }));
  });

  // Adjust
  let tune = $state({ brightness: 0, contrast: 0, saturation: 0, warmth: 0, sharpen: 0, grayscale: false });
  const filter = $derived(
    `brightness(${1 + tune.brightness * 0.5}) contrast(${1 + tune.contrast * (tune.contrast > 0 ? 1.5 : 0.9)}) saturate(${tune.grayscale ? 0 : 1 + tune.saturation}) sepia(${Math.max(0, tune.warmth) * 0.35}) hue-rotate(${Math.min(0, tune.warmth) * 25}deg)`,
  );
  // Backdrop
  let back = $state({ padding: 0.08, color: "#f2f2f7", radius: 0.03, shadow: true, transparent: false });
  // Crop / redact
  let crop = $state<Region[]>([]);
  let aspect = $state(0);
  let areas = $state<Region[]>([]);
  let style = $state<"blur" | "pixelate" | "black">("blur");
  // Resize
  let mode = $state<"percent" | "width" | "height" | "box">("percent");
  let percent = $state(50);
  let width = $state(1600);
  let height = $state(1200);
  let exact = $state(false);
  // Rotate
  let turns = $state(0);
  let flipH = $state(false);
  let flipV = $state(false);
  // PDF
  let pageSize = $state<"fit" | "a4" | "letter">("a4");
  let margin = $state(24);
  // Collage
  let collage = $state({ columns: 3, cell: 600, aspect: 1, gap: 16, background: "#ffffff", fill: true });
  let collageFormat = $state<"jpg" | "png" | "webp">("jpg");

  const pct = (v: number) => `${Math.round(v * 100)}`;
  const signed = (v: number) => (v > 0 ? "+" : "") + Math.round(v * 100);

  $effect(() => {
    const r = (() => {
      switch (id) {
        case "tune": return { files, settings: { ...tune } };
        case "backdrop": return { files, settings: { padding: back.padding, color: back.transparent ? "transparent" : back.color, radius: back.radius, shadow: back.shadow } };
        case "cropPicture": return crop.length ? { file: files[0], region: crop[0] } : null;
        case "redactPicture": return areas.length ? { file: files[0], regions: areas, style } : null;
        case "resize":
          return { files, settings: mode === "percent" ? { percent } : mode === "width" ? { width } : mode === "height" ? { height } : { width, height, exact } };
        case "rotate": return turns % 4 || flipH || flipV ? { files, turn: { quarterTurns: turns, flipHorizontal: flipH, flipVertical: flipV } } : null;
        case "imagesToPdf": return { files, pageSize, margin: pageSize === "fit" ? 0 : margin };
        case "collage": return { files, settings: { ...collage }, format: collageFormat };
      }
      return null;
    })();
    request = r;
  });

  const presets: [number, string][] = [[0, "Free"], [1, "1:1"], [4 / 3, "4:3"], [3 / 2, "3:2"], [16 / 9, "16:9"], [9 / 16, "9:16"]];
</script>

{#if id === "tune"}
  <div class="split">
    <div class="preview">{#if src}<img {src} alt="Preview" style:filter={filter} />{/if}</div>
    <div class="col controls">
      <Slider label="Brightness" bind:value={tune.brightness} min={-1} max={1} format={signed} reset={0} />
      <Slider label="Contrast" bind:value={tune.contrast} min={-1} max={1} format={signed} reset={0} />
      <Slider label="Saturation" bind:value={tune.saturation} min={-1} max={1} format={signed} reset={0} />
      <Slider label="Warmth" bind:value={tune.warmth} min={-1} max={1} format={signed} reset={0} />
      <Slider label="Sharpen" bind:value={tune.sharpen} min={0} max={1} format={pct} reset={0} />
      <label class="row"><input type="checkbox" bind:checked={tune.grayscale} /> Black &amp; white</label>
      <button class="btn small ghost" onclick={() => (tune = { brightness: 0, contrast: 0, saturation: 0, warmth: 0, sharpen: 0, grayscale: false })}>Reset all</button>
      <p class="small faint">The preview is approximate; the saved picture is processed at full size.</p>
    </div>
  </div>
{:else if id === "backdrop"}
  <div class="split">
    <div class="preview">
      {#if src}
        <div class="matte" style:padding="{back.padding * 100 * 0.6}%" style:background={back.transparent ? "transparent" : back.color}>
          <img {src} alt="Preview" style:border-radius="{back.radius * 100}%" style:box-shadow={back.shadow ? "0 10px 30px rgba(0,0,0,.35)" : "none"} />
        </div>
      {/if}
    </div>
    <div class="col controls">
      <Slider label="Padding" bind:value={back.padding} min={0} max={0.4} format={pct} />
      <Slider label="Corner radius" bind:value={back.radius} min={0} max={0.5} format={pct} />
      <label class="row"><input type="checkbox" bind:checked={back.shadow} /> Soft shadow</label>
      <label class="row"><input type="checkbox" bind:checked={back.transparent} /> Transparent background</label>
      {#if !back.transparent}
        <div class="row">
          <input type="color" bind:value={back.color} aria-label="Background colour" />
          {#each ["#f2f2f7", "#ffffff", "#111118", "#fa6403", "#fbb413", "#fdecd4"] as c (c)}
            <button class="swatch" style:background={c} aria-label="Use {c}" onclick={() => (back.color = c)}></button>
          {/each}
        </div>
      {/if}
    </div>
  </div>
{:else if id === "cropPicture"}
  <div class="row"><span class="small muted">Aspect</span><Segmented bind:value={aspect} options={presets} /></div>
  {#if src}<RegionCanvas {src} bind:regions={crop} aspect={aspect || null} />{/if}
  <p class="small muted">
    {#if crop.length && size.w}Result {Math.round(crop[0].w * size.w)} × {Math.round(crop[0].h * size.h)} px{:else}Drag across the picture to choose what to keep.{/if}
  </p>
{:else if id === "redactPicture"}
  <div class="row"><span class="small muted">Cover with</span><Segmented bind:value={style} options={[["blur", "Blur"], ["pixelate", "Pixelate"], ["black", "Black box"]]} /></div>
  {#if src}<RegionCanvas {src} bind:regions={areas} multi tint={style === "black" ? "rgba(0,0,0,.85)" : "rgba(250, 100, 3, .3)"} />{/if}
  <p class="small muted">{areas.length ? `${areas.length} area${areas.length > 1 ? "s" : ""} hidden. Drag more, or click × to remove one.` : "Drag over each face, plate or detail to hide."}</p>
{:else if id === "resize"}
  <div class="row"><Segmented bind:value={mode} options={[["percent", "Percent"], ["width", "Width"], ["height", "Height"], ["box", "Fit in box"]]} /></div>
  <div class="row gap">
    {#if mode === "percent"}
      <div class="grow"><Slider label="Scale" bind:value={percent} min={5} max={200} step={1} format={(v) => `${v}%`} /></div>
    {/if}
    {#if mode === "width" || mode === "box"}<label class="field"><span>Width (px)</span><input class="input" type="number" min="1" bind:value={width} /></label>{/if}
    {#if mode === "height" || mode === "box"}<label class="field"><span>Height (px)</span><input class="input" type="number" min="1" bind:value={height} /></label>{/if}
    {#if mode === "box"}<label class="row"><input type="checkbox" bind:checked={exact} /> Stretch to exactly this size</label>{/if}
  </div>
  {#if size.w && files.length === 1}
    {@const s = mode === "percent" ? percent / 100 : mode === "width" ? width / size.w : mode === "height" ? height / size.h : Math.min(width / size.w, height / size.h)}
    <p class="small muted">{size.w} × {size.h} → {exact && mode === "box" ? `${width} × ${height}` : `${Math.round(size.w * s)} × ${Math.round(size.h * s)}`} px</p>
  {:else if files.length > 1}<p class="small muted">Applies to all {files.length} pictures; proportions are kept.</p>{/if}
{:else if id === "rotate"}
  <div class="split">
    <div class="preview">{#if src}<img {src} alt="Preview" style:transform="rotate({turns * 90}deg) scale({flipH ? -1 : 1}, {flipV ? -1 : 1})" />{/if}</div>
    <div class="col controls">
      <div class="row">
        <button class="btn" onclick={() => (turns = (turns + 3) % 4)}><RotateCcw size={15} /> Left</button>
        <button class="btn" onclick={() => (turns = (turns + 1) % 4)}><RotateCw size={15} /> Right</button>
      </div>
      <div class="row">
        <button class="btn" class:primary={flipH} onclick={() => (flipH = !flipH)}><FlipHorizontal2 size={15} /> Mirror</button>
        <button class="btn" class:primary={flipV} onclick={() => (flipV = !flipV)}><FlipVertical2 size={15} /> Flip</button>
      </div>
      {#if files.length > 1}<p class="small muted">Applies to all {files.length} pictures.</p>{/if}
    </div>
  </div>
{:else if id === "imagesToPdf"}
  <div class="row gap">
    <label class="field"><span>Page size</span><Segmented bind:value={pageSize} options={[["a4", "A4"], ["letter", "Letter"], ["fit", "Same as picture"]]} /></label>
    {#if pageSize !== "fit"}<div class="grow"><Slider label="Margin" bind:value={margin} min={0} max={72} step={2} format={(v) => `${v} pt`} /></div>{/if}
  </div>
  <p class="small muted">Drag the list above to set the page order.</p>
{:else if id === "collage"}
  {@const rows = Math.ceil(files.length / Math.min(collage.columns, files.length))}
  <div class="split">
    <div class="preview">
      <div class="grid" style:grid-template-columns="repeat({Math.min(collage.columns, files.length)}, 1fr)" style:gap="{collage.gap / 6}px" style:padding="{collage.gap / 6}px" style:background={collage.background}>
        {#each files as f, i (f)}<div class="cell" style:aspect-ratio="{1 / collage.aspect}">{i + 1}</div>{/each}
      </div>
    </div>
    <div class="col controls">
      <Slider label="Columns" bind:value={collage.columns} min={1} max={6} step={1} />
      <Slider label="Cell width" bind:value={collage.cell} min={200} max={1600} step={50} format={(v) => `${v}px`} />
      <div class="field"><span>Cell shape</span><Segmented bind:value={collage.aspect} options={[[1, "Square"], [0.75, "Landscape"], [1.333, "Portrait"]]} /></div>
      <Slider label="Gap" bind:value={collage.gap} min={0} max={80} step={2} format={(v) => `${v}px`} />
      <div class="row"><input type="color" bind:value={collage.background} aria-label="Background" /><span class="small muted">Background</span></div>
      <label class="row"><input type="checkbox" bind:checked={collage.fill} /> Fill cells (crop to fit)</label>
      <div class="field"><span>Save as</span><Segmented bind:value={collageFormat} options={[["jpg", "JPEG"], ["png", "PNG"], ["webp", "WebP"]]} /></div>
      <p class="small faint">{files.length} pictures · {rows} rows</p>
    </div>
  </div>
{/if}

<style>
  .split { display: grid; grid-template-columns: 1fr 260px; gap: 18px; align-items: start; }
  .preview { display: grid; place-items: center; min-height: 260px; padding: 16px; border-radius: 12px; border: 1px solid var(--line); background: repeating-conic-gradient(var(--panel-2) 0 25%, var(--panel) 0 50%) 0 0 / 16px 16px; overflow: hidden; }
  .preview img { max-width: 100%; max-height: 50vh; display: block; transition: transform 0.2s; }
  .matte { display: inline-block; max-width: 100%; }
  .matte img { max-height: 40vh; }
  .controls { gap: 14px; }
  .swatch { width: 22px; height: 22px; border-radius: 50%; border: 1px solid var(--line-strong); cursor: pointer; }
  .gap { gap: 18px; align-items: flex-end; }
  .grid { display: grid; width: 100%; max-width: 420px; }
  .cell { background: color-mix(in srgb, var(--brand) 35%, var(--panel)); display: grid; place-items: center; color: white; font-weight: 700; border-radius: 2px; }
</style>
