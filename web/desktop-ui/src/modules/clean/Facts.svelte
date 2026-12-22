<script lang="ts">
  interface Props {
    /** What is empty isn't shown. */
    facts: [name: string, value: string | null | undefined][];
  }

  let { facts }: Props = $props();

  const known = $derived(facts.filter(([, value]) => value));
</script>

{#if known.length > 0}
  <dl>
    {#each known as [name, value] (name)}
      <div>
        <dt>{name}</dt>
        <dd>{value}</dd>
      </div>
    {/each}
  </dl>
{/if}

<style>
  dl {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 200px), 1fr));
    gap: var(--hu-space-3) var(--hu-space-5);
  }

  dt {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  dd {
    margin: 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
</style>
