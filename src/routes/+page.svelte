<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  let version = $state('loading…');
  $effect(() => {
    invoke<string>('parser_version').then(v => version = v).catch(e => version = `error: ${e}`);
  });
</script>

<main>
  <h1>Claude Code Session Manager</h1>
  <p>Parser version: {version}</p>
</main>
