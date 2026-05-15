<script lang="ts">
  import '$lib/styles/tokens.css';
  import '$lib/styles/reset.css';
  import Toast from '$lib/components/Toast.svelte';

  let { children } = $props();
</script>

{@render children()}
<Toast />
