<script lang="ts">
  import { fuzzyScore, type Action } from "../actions";
  import { SETTINGS, type SettingEntry } from "../settings";
  import Icon from "./Icon.svelte";

  let {
    open,
    actions,
    onclose,
    onaction,
    onsetting,
  }: {
    open: boolean;
    actions: Action[];
    onclose: () => void;
    onaction: (action: Action) => void;
    onsetting: (setting: SettingEntry) => void;
  } = $props();

  type Result =
    | { kind: "action"; action: Action; score: number }
    | { kind: "setting"; setting: SettingEntry; score: number };

  let query = $state("");
  let active = $state(0);
  let input = $state<HTMLInputElement | undefined>(undefined);
  let list = $state<HTMLDivElement | undefined>(undefined);

  const results = $derived.by((): Result[] => {
    const text = query.trim();
    const foundActions = actions
      .filter((action) => action.enabled())
      .map((action) => ({
        kind: "action" as const,
        action,
        score:
          text.length === 0
            ? 0
            : fuzzyScore(text, `${action.title} ${action.detail ?? ""}`),
      }))
      .filter(
        (entry): entry is { kind: "action"; action: Action; score: number } =>
          entry.score !== null,
      );
    const foundSettings = SETTINGS.map((setting) => ({
      kind: "setting" as const,
      setting,
      score:
        text.length === 0
          ? 0
          : fuzzyScore(
              text,
              `${setting.title} ${setting.description} ${setting.keywords.join(" ")}`,
            ),
    })).filter(
      (
        entry,
      ): entry is { kind: "setting"; setting: SettingEntry; score: number } =>
        entry.score !== null,
    );
    if (text.length > 0) {
      foundActions.sort((left, right) => right.score - left.score);
      foundSettings.sort((left, right) => right.score - left.score);
    }
    return [...foundActions, ...foundSettings];
  });

  $effect(() => {
    if (open) {
      query = "";
      active = 0;
      requestAnimationFrame(() => input?.focus());
    }
  });

  $effect(() => {
    if (!open || !list) {
      return;
    }
    void active;
    void results;
    const option = list.querySelector<HTMLElement>("[data-active='true']");
    option?.scrollIntoView({ block: "nearest" });
  });

  function run(index: number): void {
    const result = results[index];
    if (!result) {
      return;
    }
    if (result.kind === "action") {
      onaction(result.action);
    } else {
      onsetting(result.setting);
    }
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.preventDefault();
      onclose();
      return;
    }
    if (event.key === "Tab") {
      event.preventDefault();
      input?.focus();
      return;
    }
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (results.length === 0) {
        return;
      }
      active =
        event.key === "ArrowDown"
          ? (active + 1) % results.length
          : (active - 1 + results.length) % results.length;
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      run(active);
    }
  }

  function showCategory(index: number): boolean {
    if (index === 0) {
      return true;
    }
    return results[index]?.kind !== results[index - 1]?.kind;
  }
</script>

{#if open}
  <div
    class="backdrop"
    role="presentation"
    onpointerdown={(event) => {
      if (event.target === event.currentTarget) {
        onclose();
      }
    }}
  >
    <div class="dialog" role="dialog" aria-modal="true" aria-label="Command palette">
      <div class="search">
        <Icon name="search" size={16} />
        <input
          bind:this={input}
          bind:value={query}
          role="combobox"
          aria-label="Search actions and settings"
          aria-expanded="true"
          aria-controls="palette-results"
          aria-autocomplete="list"
          aria-activedescendant={results[active] ? `palette-${active}` : undefined}
          placeholder="Search actions and settings"
          autocomplete="off"
          spellcheck="false"
          oninput={() => (active = 0)}
          {onkeydown}
        />
      </div>

      <div class="results" id="palette-results" role="listbox" bind:this={list}>
        {#if results.length === 0}
          <p class="empty">No results for "{query}"</p>
        {:else}
          {#each results as result, index (result.kind === "action" ? result.action.id : result.setting.id)}
            {#if showCategory(index)}
              <div class="category" role="presentation">
                {result.kind === "action" ? "Actions" : "Settings"}
              </div>
            {/if}
            {@const isActive = index === active}
            {@const isAction = result.kind === "action"}
            <div
              id={`palette-${index}`}
              role="option"
              tabindex="-1"
              aria-selected={isActive}
              data-active={isActive}
              class="option"
              class:active={isActive}
              onpointerenter={() => (active = index)}
              onclick={() => run(index)}
              onkeydown={(event) => {
                if (event.key === "Enter" || event.key === " ") {
                  event.preventDefault();
                  run(index);
                }
              }}
            >
              <span class="icon">
                <Icon
                  name={isAction ? result.action.icon : "settings"}
                  size={16}
                />
              </span>
              <span class="text">
                <span class="title">
                  {isAction ? result.action.title : result.setting.title}
                </span>
                <span class="detail">
                  {isAction
                    ? (result.action.detail ?? result.action.category)
                    : `Settings · ${result.setting.page}`}
                </span>
              </span>
              {#if isAction && result.action.shortcut}
                <kbd>{result.action.shortcut}</kbd>
              {/if}
              {#if isAction && result.action.alternateShortcut}
                <kbd>{result.action.alternateShortcut}</kbd>
              {/if}
            </div>
          {/each}
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    z-index: 70;
    inset: 0;
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding-top: 12vh;
    background: var(--surface-smoke);
    animation: fade-in var(--motion-fast) var(--ease-standard);
  }

  .dialog {
    display: flex;
    width: min(580px, calc(100vw - 48px));
    max-height: 62vh;
    flex-direction: column;
    overflow: hidden;
    border: 1px solid var(--stroke-strong);
    border-radius: var(--radius-flyout);
    background: var(--surface-flyout);
    box-shadow: var(--shadow-flyout);
    animation: fade-in var(--motion-fast) var(--ease-standard);
  }

  .search {
    display: flex;
    height: 44px;
    flex: none;
    align-items: center;
    gap: var(--space-2);
    padding: 0 var(--space-4);
    border-bottom: 1px solid var(--stroke-divider);
    color: var(--text-secondary);
  }

  .search:focus-within {
    box-shadow: inset 0 -2px 0 var(--accent);
  }

  input {
    width: auto;
    min-width: 0;
    height: 100%;
    flex: 1;
    padding: 0;
    border: 0;
    outline: 0;
    background: transparent;
    color: var(--text-primary);
    font-size: var(--text-body-size);
  }

  input::placeholder {
    color: var(--text-secondary);
  }

  .results {
    display: flex;
    min-height: 0;
    flex-direction: column;
    padding: var(--space-1);
    overflow-y: auto;
  }

  .category {
    padding: var(--space-2) var(--space-3) var(--space-1);
    color: var(--text-secondary);
    font-size: var(--text-caption-size);
    line-height: var(--text-caption-line);
  }

  .option {
    display: flex;
    min-height: 44px;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-1) var(--space-3);
    border-radius: var(--radius-control);
    color: var(--text-primary);
  }

  .option.active {
    background: var(--surface-subtle-hover);
  }

  .icon {
    display: inline-flex;
    width: 20px;
    height: 20px;
    flex: none;
    align-items: center;
    justify-content: center;
    color: var(--text-secondary);
  }

  .text {
    display: flex;
    min-width: 0;
    flex: 1;
    flex-direction: column;
  }

  .title {
    overflow: hidden;
    font-size: var(--text-body-size);
    line-height: var(--text-body-line);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .detail {
    overflow: hidden;
    color: var(--text-secondary);
    font-size: var(--text-caption-size);
    line-height: var(--text-caption-line);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  kbd {
    flex: none;
    padding: 0 var(--space-1);
    border: 1px solid var(--stroke-control);
    border-radius: var(--radius-control);
    color: var(--text-secondary);
    font-family: var(--font-mono);
    font-size: var(--text-caption-size);
    line-height: var(--text-caption-line);
  }

  .empty {
    margin: 0;
    padding: var(--space-4);
    color: var(--text-secondary);
    text-align: center;
  }

  @media (forced-colors: active) {
    .dialog {
      border-color: ButtonText;
      background: Canvas;
    }

    .option.active {
      background: Highlight;
      color: HighlightText;
    }
  }
</style>
