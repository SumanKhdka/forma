<script lang="ts">
  import {
    Shrink, Tag, SlidersHorizontal, Frame, Crop, EyeOff, Scaling, RotateCw, FileImage, LayoutGrid, Scissors, Gauge, Link,
    Camera, SplitSquareHorizontal, VideoOff, AudioWaveform, AudioLines, Headphones, VolumeX, Highlighter, Files, Layers,
    FileStack, FolderOpen, Copy, ClipboardList, CopyPlus, Hash, Archive, Image, Film, Music, FileText, Captions, Wand,
  } from "lucide-svelte";

  let { id, size = 18, stroke = 1.9 }: { id: string; size?: number; stroke?: number } = $props();

  const map: Record<string, typeof Image> = {
    compress: Shrink, metadata: Tag, tune: SlidersHorizontal, backdrop: Frame, cropPicture: Crop, redactPicture: EyeOff,
    resize: Scaling, rotate: RotateCw, imagesToPdf: FileImage, collage: LayoutGrid, trimVideo: Scissors, cropVideo: Crop,
    speed: Gauge, join: Link, frames: Camera, splitVideo: SplitSquareHorizontal, redactVideo: VideoOff, normalize: AudioWaveform,
    visualize: AudioLines, trimAudio: Scissors, channels: Headphones, bleep: VolumeX, markupPdf: Highlighter, mergePdf: Files,
    pagesPdf: Layers, splitPdf: FileStack, reveal: FolderOpen, copyFiles: Copy, copyPaths: ClipboardList, duplicate: CopyPlus,
    checksum: Hash, zip: Archive, picture: Image, movie: Film, sound: Music, page: FileText, caption: Captions,
  };
  const Component = $derived(map[id] ?? Wand);
</script>

<Component {size} strokeWidth={stroke} />
