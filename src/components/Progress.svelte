<script lang="ts">
  let { value }: { value: number } = $props();
</script>

<div class="progress" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(value * 100)}>
  <div style:width="{Math.max(2, value * 100)}%"></div>
</div>
