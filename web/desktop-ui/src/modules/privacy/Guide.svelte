<!-- A checklist that ships with the app. The ticks stay on this PC. -->
<script lang="ts">
  import { Button } from '@huter/design-system';

  import { reveal } from '../../lib/reveal';
  import { privacyApi, why, type Guide } from './api';

  let { id }: { id: string } = $props();

  let guide = $state<Guide>();
  let error = $state<string>();
  /** What went wrong with one step, said under it. */
  let failed = $state.raw<{ step: string; text: string }>();

  async function load() {
    try {
      guide = (await (await privacyApi()).guides()).find((g) => g.id === id);
    } catch (thrown) {
      error = why(thrown);
    }
  }
  void load();

  async function run(action: () => Promise<unknown>, step?: string) {
    error = undefined;
    failed = undefined;
    try {
      await action();
    } catch (thrown) {
      if (step) failed = { step, text: why(thrown) };
      else error = why(thrown);
    }
    await load();
  }

  const tick = (step: string, done: boolean) => run(async () => (await privacyApi()).tick(id, step, done), step);
  const clear = () => run(async () => (await privacyApi()).clear(id));
  const open = (step: string) => run(async () => (await privacyApi()).open(id, step), step);

  const ticked = $derived(guide?.sections.some((s) => s.steps.some((step) => step.done)));
</script>

<div class="page">
  {#if error}<p role="alert">{error}</p>{/if}
  {#if guide}
    <h2>{guide.title}</h2>
    <p>{guide.intro} Checked on {guide.checked}. Your ticks stay on this PC.</p>
    {#if ticked}<div><Button onclick={clear}>Clear my ticks</Button></div>{/if}
    {#each guide.sections as section (section.id)}
      <section aria-label={section.title}>
        <h3>{section.title}</h3>
        <ul>
          {#each section.steps as step (step.id)}
            <li>
              <label>
                <input type="checkbox" checked={step.done} onchange={(e) => tick(step.id, e.currentTarget.checked)} />
                {step.text}
              </label>
              <div class="more">
                <p>{step.why}</p>
                {#if step.link}
                  <Button kind="quiet" onclick={() => open(step.id)}>Open {step.link_label}</Button>
                  <span>{step.link}</span>
                {/if}
                {#if failed?.step === step.id}<p role="alert" {@attach reveal}>{failed.text}</p>{/if}
              </div>
            </li>
          {/each}
        </ul>
      </section>
    {/each}
  {/if}
</div>

<style>
  .page {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-4);
  }

  h2 {
    font: 700 1.25rem / 1.35 var(--hu-font-display);
  }

  h3 {
    font: 700 1rem / 1.35 var(--hu-font-display);
  }

  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-3);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  ul {
    display: grid;
    gap: var(--hu-space-4);
  }

  label {
    display: flex;
    gap: var(--hu-space-3);
    font-weight: 600;
  }

  input {
    flex: none;
    width: 18px;
    height: 18px;
    margin-top: 2px;
    accent-color: var(--hu-accent);
  }

  .more {
    display: grid;
    justify-items: start;
    gap: 6px;
    padding-left: 30px;
  }

  p,
  span {
    color: var(--hu-text-2);
  }

  span {
    font-size: var(--hu-size-14);
    overflow-wrap: anywhere;
  }
</style>
