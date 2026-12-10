<script lang="ts">
  import { nextIndex } from "../controls";
  import Icon from "./Icon.svelte";

  export interface SelectOption {
    value: string;
    label: string;
  }

  let {
    options,
    value,
    disabled = false,
    labelId,
    ariaLabel,
    onchange,
  }: {
    options: SelectOption[];
    value: string;
    disabled?: boolean;
    labelId?: string;
    ariaLabel?: string;
    onchange: (value: string) => void;
  } = $props();

  let open = $state(false);
  let active = $state(-1);
  let root: HTMLDivElement;
  let button: HTMLButtonElement;

  const listId = `select-${Math.random().toString(36).slice(2, 9)}`;
  const selectedIndex = $derived(
    options.findIndex((option) => option.value === value),
  );
  const selected = $derived(
    selectedIndex >= 0 ? options[selectedIndex] : undefined,
  );

  function openList(): void {
    if (disabled) {
      return;
    }
    active = selectedIndex >= 0 ? selectedIndex : 0;
    open = true;
  }

  function closeList(focus = false): void {
    open = false;
    if (focus) {
      button?.focus();
    }
  }

  function choose(index: number): void {
    const option = options[index];
    if (!option) {
      return;
    }
    onchange(option.value);
    closeList(true);
  }

  function onkeydown(event: KeyboardEvent): void {
    if (disabled) {
      return;
    }
    if (!open) {
      if (["ArrowDown", "ArrowUp", "Enter", " "].includes(event.key)) {
        event.preventDefault();
        openList();
      }
      return;
    }
    switch (event.key) {
      case "Escape":
        event.preventDefault();
        closeList(true);
        break;
      case "Enter":
      case " ":
        event.preventDefault();
        choose(active);
        break;
      case "Tab":
        closeList();
        break;
      default: {
        const next = nextIndex(options.length, active, event.key);
        if (next !== null) {
          event.preventDefault();
          active = next;
        }
      }
    }
  }

  $effect(() => {
    if (!open) {
      return;
    }
    const onpointerdown = (event: PointerEvent) => {
      if (root && event.target instanceof Node && !root.contains(event.target)) {
        closeList();
      }
    };
    window.addEventListener("pointerdown", onpointerdown);
    return () => window.removeEventListener("pointerdown", onpointerdown);
  });
</script>

<div class="select" bind:this={root}>
  <button
    bind:this={button}
    type="button"
    class="control"
    class:open
    role="combobox"
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-controls={open ? listId : undefined}
    aria-activedescendant={open ? `${listId}-${active}` : undefined}
    aria-labelledby={labelId}
    aria-label={ariaLabel}
    {disabled}
    onclick={() => (open ? closeList() : openList())}
    onkeydown={onkeydown}
  >
    <span class="value">{selected?.label ?? ""}</span>
    <Icon name="chevronDown" size={12} />
  </button>

  {#if open}
    <ul class="listbox" id={listId} role="listbox" tabindex="-1">
      {#each options as option, index (option.value)}
        <li
          id={`${listId}-${index}`}
          role="option"
          aria-selected={option.value === value}
          class:active={index === active}
          class:selected={option.value === value}
          onpointerenter={() => (active = index)}
          onclick={() => choose(index)}
          onkeydown={(event) => {
            if (event.key === "Enter" || event.key === " ") {
              event.preventDefault();
              choose(index);
            }
          }}
        >
          <span class="option-label">{option.label}</span>
          {#if option.value === value}
            <Icon name="check" size={12} />
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .select {
    position: relative;
    display: inline-flex;
    min-width: 168px;
  }

  .control {
    display: flex;
    width: 100%;
    height: var(--control-height);
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: 0 var(--space-2) 0 var(--space-3);
    border: 1px solid var(--stroke-control);
    border-radius: var(--radius-control);
    background: var(--surface-control);
    color: var(--text-primary);
    font-size: var(--text-body-size);
    line-height: var(--text-body-line);
  }

  .control:hover:not(:disabled),
  .control.open {
    background: var(--surface-control-hover);
  }

  .control:active:not(:disabled) {
    background: var(--surface-control-pressed);
  }

  .control:disabled {
    color: var(--text-disabled);
  }

  .value {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .listbox {
    position: absolute;
    z-index: 40;
    top: calc(100% + var(--space-1));
    right: 0;
    display: flex;
    min-width: 100%;
    max-height: 288px;
    margin: 0;
    padding: var(--space-1);
    overflow-y: auto;
    border: 1px solid var(--stroke-strong);
    border-radius: var(--radius-flyout);
    background: var(--surface-flyout);
    box-shadow: var(--shadow-flyout);
    list-style: none;
    animation: fade-in var(--motion-fast) var(--ease-standard);
  }

  .listbox {
    flex-direction: column;
  }

  li {
    display: flex;
    min-height: 32px;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: 0 var(--space-2) 0 var(--space-3);
    border-radius: var(--radius-control);
    color: var(--text-primary);
    white-space: nowrap;
  }

  li.active {
    background: var(--surface-subtle-hover);
  }

  li.selected {
    color: var(--accent-text);
  }

  .option-label {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  @media (forced-colors: active) {
    .control,
    .listbox {
      border-color: ButtonText;
      background: Canvas;
      color: CanvasText;
    }

    li.active {
      background: Highlight;
      color: HighlightText;
    }
  }
</style>
