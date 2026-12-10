<script lang="ts">
  import type { Snippet } from "svelte";

  import Icon from "./Icon.svelte";

  export interface TableColumn {
    key: string;
    label: string;
    align?: "start" | "end";
    mono?: boolean;
  }

  export interface TableRow {
    id: string;
    cells: Record<string, string>;
  }

  let {
    columns,
    rows,
    sortKey,
    sortDirection = "asc",
    onsort,
    caption,
    actions,
    empty,
  }: {
    columns: TableColumn[];
    rows: TableRow[];
    sortKey?: string;
    sortDirection?: "asc" | "desc";
    onsort?: (key: string) => void;
    caption: string;
    actions?: Snippet<[TableRow]>;
    empty?: Snippet;
  } = $props();
</script>

<div class="scroll">
  <table>
    <caption class="visually-hidden">{caption}</caption>
    <thead>
      <tr>
        {#each columns as column (column.key)}
          <th
            class:end={column.align === "end"}
            aria-sort={sortKey === column.key
              ? sortDirection === "asc"
                ? "ascending"
                : "descending"
              : "none"}
          >
            <button type="button" onclick={() => onsort?.(column.key)}>
              <span>{column.label}</span>
              {#if sortKey === column.key}
                <Icon
                  name={sortDirection === "asc" ? "chevronUp" : "chevronDown"}
                  size={10}
                />
              {:else}
                <span class="sort-placeholder"><Icon name="sort" size={10} /></span>
              {/if}
            </button>
          </th>
        {/each}
        {#if actions}
          <th class="actions"><span class="visually-hidden">Actions</span></th>
        {/if}
      </tr>
    </thead>
    <tbody>
      {#if rows.length === 0 && empty}
        <tr class="empty">
          <td colspan={columns.length + (actions ? 1 : 0)}>
            {@render empty()}
          </td>
        </tr>
      {:else}
        {#each rows as row (row.id)}
          <tr>
            {#each columns as column (column.key)}
              <td class:end={column.align === "end"} class:mono={column.mono}>
                {row.cells[column.key] ?? ""}
              </td>
            {/each}
            {#if actions}
              <td class="actions">{@render actions(row)}</td>
            {/if}
          </tr>
        {/each}
      {/if}
    </tbody>
  </table>
</div>

<style>
  .scroll {
    overflow: auto;
    border: 1px solid var(--stroke-divider);
    border-radius: var(--radius-window);
    background: var(--surface-layer);
  }

  table {
    width: 100%;
    border-collapse: collapse;
    table-layout: auto;
  }

  th {
    position: sticky;
    z-index: 2;
    top: 0;
    height: 36px;
    padding: 0 var(--space-3);
    border-bottom: 1px solid var(--stroke-divider);
    background: var(--surface-solid);
    color: var(--text-secondary);
    font-size: var(--text-caption-size);
    font-weight: 400;
    line-height: var(--text-caption-line);
    text-align: left;
    white-space: nowrap;
  }

  th:first-child {
    padding-left: var(--space-4);
  }

  th button {
    display: inline-flex;
    width: 100%;
    align-items: center;
    gap: var(--space-1);
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: inherit;
  }

  th button:hover {
    color: var(--text-primary);
  }

  th.end,
  td.end {
    text-align: right;
  }

  th.end button {
    justify-content: flex-end;
  }

  .sort-placeholder {
    opacity: 0;
  }

  th button:hover .sort-placeholder,
  th button:focus-visible .sort-placeholder {
    opacity: 0.5;
  }

  td {
    height: var(--table-row-height);
    padding: 0 var(--space-3);
    border-bottom: 1px solid var(--stroke-divider);
    color: var(--text-primary);
    font-size: var(--text-body-size);
    line-height: var(--text-body-line);
    white-space: nowrap;
  }

  td:first-child {
    padding-left: var(--space-4);
  }

  td.mono {
    font-family: var(--font-mono);
    font-size: var(--mono-size);
  }

  tbody tr:last-child td {
    border-bottom: 0;
  }

  tbody tr:hover td {
    background: var(--surface-subtle-hover);
  }

  .actions {
    width: 44px;
    padding-right: var(--space-2);
    text-align: right;
  }

  .empty td {
    height: 96px;
    color: var(--text-secondary);
    text-align: center;
    white-space: normal;
  }

  .empty:hover td {
    background: transparent;
  }

  @media (forced-colors: active) {
    .scroll,
    th,
    td {
      border-color: ButtonText;
    }

    th {
      background: Canvas;
      color: CanvasText;
    }
  }
</style>
